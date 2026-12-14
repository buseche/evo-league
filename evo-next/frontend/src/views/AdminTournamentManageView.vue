<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { fetchPatchTeams } from '@/api/patches'
import { useRoute, useRouter } from 'vue-router'
import { storeToRefs } from 'pinia'
import type { AdminPlayer, EntryInput, PatchTeam, ScorePayload, TournamentMatch } from '@/api/types'
import KnockoutEditor from '@/components/KnockoutEditor.vue'
import PlayerPicker from '@/components/PlayerPicker.vue'
import ScoreEditor from '@/components/ScoreEditor.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import TeamSelect from '@/components/TeamSelect.vue'
import { useNotify } from '@/composables/useNotify'
import { useTournamentsStore } from '@/stores/tournaments'
import { entryNames, groupByRound } from '@/utils/tournament'

const route = useRoute()
const router = useRouter()
const id = Number(route.params.id)
const store = useTournamentsStore()
const notify = useNotify()
const { detail, loading, error } = storeToRefs(store)

const selected = ref<AdminPlayer[]>([])
// playerId -> teamIndex; only meaningful when the tournament has a patch.
const teamByPlayer = ref<Record<number, number | null>>({})
const patchTeams = ref<PatchTeam[]>([])

const t = computed(() => detail.value?.tournament ?? null)
const names = computed(() => entryNames(detail.value?.entries ?? []))
const groupMatches = computed(() => (detail.value?.matches ?? []).filter((m) => m.stage === 'group'))
const finalLeagueMatches = computed(() => (detail.value?.matches ?? []).filter((m) => m.stage === 'final_league'))
const ties = computed(() => detail.value?.ties ?? [])
const thirdPlace = computed(() => detail.value?.thirdPlace ?? null)
const hasKnockout = computed(() => ties.value.length > 0 || thirdPlace.value !== null)
const phase1Title = computed(() => (t.value?.numGroups === 1 ? 'Liga' : 'Fase de grupos'))
// A league without final phase finishes on its last result, so /advance (409 from finished) never applies to it.
const ADVANCED_TOAST = { knockout: 'Eliminatoria generada', league: 'Liguilla final generada' } as const
const isKnockoutOnly = computed(() => t.value?.groupStage === false)
const canAdvance = computed(() => !isKnockoutOnly.value && t.value?.status === 'groups' && t.value.finalFormat !== 'none')
const groupsEditable = computed(() => t.value?.status === 'groups' || (t.value?.status === 'finished' && t.value.finalFormat === 'none'))
const finalLeagueEditable = computed(() => t.value?.status === 'final_league' || t.value?.status === 'finished')
const knockoutEditable = computed(() => t.value?.status === 'knockout' || t.value?.status === 'finished')
const minPlayers = computed(() => (isKnockoutOnly.value ? 2 : 2 * (t.value?.numGroups ?? 1)))
const MAX_KNOCKOUT_PLAYERS = 64
const canDraw = computed(() => !!t.value && selected.value.length >= minPlayers.value && (!isKnockoutOnly.value || selected.value.length <= MAX_KNOCKOUT_PLAYERS))
// The backend enforces this at draw time (422); the hint only anticipates it.
const thirdPlaceHint = computed(() => isKnockoutOnly.value && t.value?.thirdPlace === true && selected.value.length < 4)
const drawLabel = (mode: string) => (isKnockoutOnly.value ? `Sortear cuadro (${mode})` : `Sortear (${mode})`)
const allGroupPlayed = computed(() => groupMatches.value.length > 0 && groupMatches.value.every((m) => m.status === 'played'))
const champion = computed(() => (detail.value?.champion != null ? names.value[detail.value.champion] : null))

// Seed order = entry seed order so reorder state survives reloads.
watch(
  () => detail.value?.entries,
  (entries) => {
    if (detail.value?.tournament.status !== 'draft' || !entries) return
    const sorted = [...entries].sort((a, b) => (a.seed ?? 0) - (b.seed ?? 0))
    selected.value = sorted.map((e) => ({ id: e.playerId, name: e.playerName }))
    teamByPlayer.value = Object.fromEntries(sorted.map((e) => [e.playerId, e.teamIndex]))
  },
  { immediate: true },
)

const hasPatch = computed(() => t.value?.patchId != null)
const entries = (): EntryInput[] =>
  selected.value.map((p) => ({ playerId: p.id, teamIndex: hasPatch.value ? (teamByPlayer.value[p.id] ?? null) : null }))
const usedTeamsExcept = (playerId: number): number[] =>
  Object.entries(teamByPlayer.value).filter(([pid, idx]) => Number(pid) !== playerId && idx != null).map(([, idx]) => idx as number)
const setTeam = (playerId: number, index: number | null) => {
  teamByPlayer.value = { ...teamByPlayer.value, [playerId]: index }
}

// Teams load once the detail reveals which patch the tournament uses.
watch(
  () => t.value?.patchId,
  async (patchId) => {
    if (patchId == null) return
    try {
      patchTeams.value = await fetchPatchTeams(patchId)
    } catch {
      patchTeams.value = []
      store.error = 'No se pudieron cargar los equipos del parche'
    }
  },
  { immediate: true },
)

async function draw(mode: 'random' | 'seeded'): Promise<void> {
  // Entries must be persisted first so the draw (and seed order) uses the picker state.
  if ((await store.saveEntries(id, entries())) && (await store.draw(id, mode))) void notify.success(isKnockoutOnly.value ? 'Cuadro sorteado' : 'Grupos sorteados')
}

async function saveEntries(): Promise<void> {
  if (await store.saveEntries(id, entries())) void notify.success('Lista de jugadores guardada')
}

async function onSave(m: TournamentMatch, p: ScorePayload): Promise<void> {
  if (await store.saveScore(id, m.id, p)) void notify.success('Resultado guardado')
}

async function onAdvance(): Promise<void> {
  const format = t.value?.finalFormat === 'league' ? 'league' : 'knockout'
  if (await store.advance(id)) void notify.success(ADVANCED_TOAST[format])
}

async function onReset(): Promise<void> {
  const ok = await notify.confirm({
    title: 'Volver a borrador',
    text: 'Se perderán los grupos, partidos y resultados del torneo. Se conservarán la configuración y los jugadores inscritos.',
    confirmText: 'Volver a borrador',
    danger: true,
  })
  if (ok && (await store.reset(id))) void notify.success('Torneo devuelto a borrador')
}

async function onDelete(): Promise<void> {
  const ok = await notify.confirm({
    title: 'Eliminar torneo',
    text: 'Se eliminará el torneo completo: jugadores, grupos, partidos y resultados. Esta acción no se puede deshacer.',
    confirmText: 'Eliminar',
    danger: true,
  })
  if (ok && (await store.remove(id))) {
    void notify.success('Torneo eliminado')
    await router.push('/admin/tournaments')
  }
}

onMounted(() => store.loadDetail(id))
</script>

<template>
  <div>
    <div v-if="error" class="alert alert-danger" data-test="error">{{ error }}</div>
    <template v-if="t">
      <div class="d-flex align-items-center mb-3">
        <h4 class="mb-0 mr-2">{{ t.name }}</h4><StatusBadge :status="t.status" />
        <div class="ml-auto">
          <button v-if="t.status !== 'draft'" type="button" class="btn btn-sm btn-outline-warning mr-1" :disabled="loading" data-test="reset-tournament" @click="onReset">Volver a borrador</button>
          <button type="button" class="btn btn-sm btn-outline-danger" :disabled="loading" data-test="delete-tournament" @click="onDelete">Eliminar</button>
        </div>
      </div>

      <div v-if="t.status === 'draft'" class="card" data-test="panel-draft">
        <div class="card-header"><h3 class="card-title">Jugadores</h3></div>
        <div class="card-body"><PlayerPicker v-model:selected="selected">
            <template v-if="hasPatch" #row="{ player }">
              <TeamSelect :label="`Equipo de ${player.name}`" :teams="patchTeams" :model-value="teamByPlayer[player.id] ?? null" :used-indexes="usedTeamsExcept(player.id)" @update:model-value="setTeam(player.id, $event)" />
            </template>
          </PlayerPicker></div>
        <div class="card-footer">
          <button type="button" class="btn btn-secondary mr-2" :disabled="loading" data-test="save-entries" @click="saveEntries">Guardar lista</button>
          <button type="button" class="btn btn-primary mr-2" :disabled="!canDraw || loading" data-test="draw-random" @click="draw('random')">{{ drawLabel('aleatorio') }}</button>
          <button type="button" class="btn btn-primary" :disabled="!canDraw || loading" data-test="draw-seeded" @click="draw('seeded')">{{ drawLabel('por orden') }}</button>
          <small v-if="!canDraw" class="text-muted ml-2">{{ isKnockoutOnly && selected.length > MAX_KNOCKOUT_PLAYERS ? `Máximo ${MAX_KNOCKOUT_PLAYERS} jugadores.` : `Se necesitan al menos ${minPlayers} jugadores.` }}</small>
          <small v-if="thirdPlaceHint" class="text-warning ml-2" data-test="third-place-hint">El tercer puesto necesita al menos 4 jugadores; el sorteo lo rechazará con menos.</small>
        </div>
      </div>

      <div v-if="champion" class="alert alert-success" data-test="champion">
        <i class="fas fa-trophy mr-2" />Campeón: <strong>{{ champion }}</strong>
      </div>

      <div v-if="!isKnockoutOnly && (groupsEditable || ((t.status === 'final_league' || t.status === 'knockout' || t.status === 'finished') && groupMatches.length))" class="card" data-test="panel-groups">
        <div class="card-header">
          <h3 class="card-title">{{ phase1Title }}</h3>
          <div v-if="canAdvance" class="card-tools">
            <button type="button" class="btn btn-sm btn-warning" :disabled="!allGroupPlayed || loading" data-test="advance" @click="onAdvance">Pasar a fase final</button>
          </div>
        </div>
        <div class="card-body">
          <template v-if="groupsEditable">
            <div v-for="[round, ms] in groupByRound(groupMatches)" :key="round">
              <h6 class="text-muted">Jornada {{ round }}</h6>
              <ScoreEditor v-for="m in ms" :key="`${m.id}-${m.homeScore}-${m.awayScore}`" :match="m" :names="names" :busy="loading" @save="onSave(m, $event)" />
            </div>
          </template>
          <p v-else class="text-muted mb-0">{{ t.numGroups === 1 ? 'Liga completada.' : 'Fase de grupos completada.' }}</p>
        </div>
      </div>

      <div v-if="t.status === 'final_league' || (t.status === 'finished' && finalLeagueMatches.length)" class="card" data-test="panel-final-league">
        <div class="card-header"><h3 class="card-title">Liguilla final</h3></div>
        <div class="card-body">
          <div v-for="[round, ms] in groupByRound(finalLeagueMatches)" :key="round">
            <h6 class="text-muted">Jornada {{ round }}</h6>
            <template v-for="m in ms" :key="m.id">
              <ScoreEditor v-if="finalLeagueEditable" :key="`${m.id}-${m.homeScore}-${m.awayScore}`" :match="m" :names="names" :busy="loading" @save="onSave(m, $event)" />
              <p v-else class="mb-1">{{ names[m.homeEntryId ?? -1] ?? '-' }} {{ m.homeScore }} - {{ m.awayScore }} {{ names[m.awayEntryId ?? -1] ?? '-' }}</p>
            </template>
          </div>
        </div>
      </div>

      <div v-if="(t.status === 'knockout' || t.status === 'finished') && hasKnockout" class="card" data-test="panel-knockout">
        <div class="card-header"><h3 class="card-title">Eliminatoria</h3></div>
        <div class="card-body">
          <KnockoutEditor :ties="ties" :third-place="thirdPlace" :names="names" :editable="knockoutEditable" :busy="loading" @save="onSave" />
        </div>
      </div>
    </template>
  </div>
</template>
