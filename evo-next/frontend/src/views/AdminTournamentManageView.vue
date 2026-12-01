<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { storeToRefs } from 'pinia'
import type { AdminPlayer, ScorePayload, TournamentMatch } from '@/api/types'
import PlayerPicker from '@/components/PlayerPicker.vue'
import ScoreEditor from '@/components/ScoreEditor.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import { useTournamentsStore } from '@/stores/tournaments'
import { entryNames, groupByRound } from '@/utils/tournament'

const route = useRoute()
const id = Number(route.params.id)
const store = useTournamentsStore()
const { detail, loading, error } = storeToRefs(store)

const selected = ref<AdminPlayer[]>([])

const t = computed(() => detail.value?.tournament ?? null)
const names = computed(() => entryNames(detail.value?.entries ?? []))
const groupMatches = computed(() => (detail.value?.matches ?? []).filter((m) => m.stage === 'group'))
const knockoutMatches = computed(() => (detail.value?.matches ?? []).filter((m) => m.stage === 'knockout'))
const canDraw = computed(() => !!t.value && selected.value.length >= 2 * t.value.numGroups)
const allGroupPlayed = computed(() => groupMatches.value.length > 0 && groupMatches.value.every((m) => m.status === 'played'))
const editable = computed(() => t.value?.status === 'groups' || t.value?.status === 'knockout')
const champion = computed(() => (detail.value?.champion != null ? names.value[detail.value.champion] : null))

// Seed order = entry seed order so reorder state survives reloads.
watch(
  () => detail.value?.entries,
  (entries) => {
    if (detail.value?.tournament.status !== 'draft' || !entries) return
    selected.value = [...entries].sort((a, b) => (a.seed ?? 0) - (b.seed ?? 0)).map((e) => ({ id: e.playerId, name: e.playerName }))
  },
  { immediate: true },
)

const ids = () => selected.value.map((p) => p.id)

async function draw(mode: 'random' | 'seeded'): Promise<void> {
  // Entries must be persisted first so the draw (and seed order) uses the picker state.
  if (await store.saveEntries(id, ids())) await store.draw(id, mode)
}

const saveEntries = () => store.saveEntries(id, ids())
const onSave = (m: TournamentMatch, p: ScorePayload) => store.saveScore(id, m.id, p)

onMounted(() => store.loadDetail(id))
</script>

<template>
  <div>
    <div v-if="error" class="alert alert-danger" data-test="error">{{ error }}</div>
    <template v-if="t">
      <div class="d-flex align-items-center mb-3">
        <h4 class="mb-0 mr-2">{{ t.name }}</h4><StatusBadge :status="t.status" />
      </div>

      <div v-if="t.status === 'draft'" class="card" data-test="panel-draft">
        <div class="card-header"><h3 class="card-title">Jugadores</h3></div>
        <div class="card-body"><PlayerPicker v-model:selected="selected" /></div>
        <div class="card-footer">
          <button type="button" class="btn btn-secondary mr-2" :disabled="loading" data-test="save-entries" @click="saveEntries">Guardar lista</button>
          <button type="button" class="btn btn-primary mr-2" :disabled="!canDraw || loading" data-test="draw-random" @click="draw('random')">Sortear (aleatorio)</button>
          <button type="button" class="btn btn-primary" :disabled="!canDraw || loading" data-test="draw-seeded" @click="draw('seeded')">Sortear (por orden)</button>
          <small v-if="!canDraw" class="text-muted ml-2">Se necesitan al menos {{ 2 * t.numGroups }} jugadores.</small>
        </div>
      </div>

      <div v-if="champion" class="alert alert-success" data-test="champion">
        <i class="fas fa-trophy mr-2" />Campeón: <strong>{{ champion }}</strong>
      </div>

      <div v-if="t.status === 'groups' || (t.status === 'knockout' && groupMatches.length)" class="card" data-test="panel-groups">
        <div class="card-header">
          <h3 class="card-title">Fase de grupos</h3>
          <div v-if="t.status === 'groups'" class="card-tools">
            <button type="button" class="btn btn-sm btn-warning" :disabled="!allGroupPlayed || loading" data-test="knockout" @click="store.startKnockout(id)">Generar eliminatoria</button>
          </div>
        </div>
        <div class="card-body">
          <template v-if="editable && t.status === 'groups'">
            <div v-for="[round, ms] in groupByRound(groupMatches)" :key="round">
              <h6 class="text-muted">Jornada {{ round }}</h6>
              <ScoreEditor v-for="m in ms" :key="`${m.id}-${m.homeScore}-${m.awayScore}`" :match="m" :names="names" :busy="loading" @save="onSave(m, $event)" />
            </div>
          </template>
          <p v-else class="text-muted mb-0">Fase de grupos completada.</p>
        </div>
      </div>

      <div v-if="t.status === 'knockout' || t.status === 'finished'" class="card" data-test="panel-knockout">
        <div class="card-header"><h3 class="card-title">Eliminatoria</h3></div>
        <div class="card-body">
          <template v-for="[round, ms] in groupByRound(knockoutMatches)" :key="round">
            <h6 class="text-muted">Ronda {{ round }}</h6>
            <template v-for="m in ms" :key="m.id">
              <ScoreEditor v-if="t.status === 'knockout'" :key="`${m.id}-${m.homeScore}-${m.awayScore}`" :match="m" :names="names" :busy="loading" @save="onSave(m, $event)" />
              <p v-else class="mb-1">
                {{ names[m.homeEntryId ?? -1] ?? '-' }} {{ m.homeScore }} - {{ m.awayScore }} {{ names[m.awayEntryId ?? -1] ?? '-' }}
              </p>
            </template>
          </template>
        </div>
      </div>
    </template>
  </div>
</template>
