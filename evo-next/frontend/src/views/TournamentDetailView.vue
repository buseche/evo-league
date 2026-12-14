<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useRoute } from 'vue-router'
import { storeToRefs } from 'pinia'
import BracketView from '@/components/BracketView.vue'
import EmptyState from '@/components/EmptyState.vue'
import FixtureList from '@/components/FixtureList.vue'
import PodiumCard from '@/components/PodiumCard.vue'
import PlayerLink from '@/components/PlayerLink.vue'
import StandingsTable from '@/components/StandingsTable.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import TieCard from '@/components/TieCard.vue'
import { useTournamentsStore } from '@/stores/tournaments'
import { entryNames, entryEmblems, entryPlayerIds, entryTeams, nameOf, phase1Title } from '@/utils/tournament'

const route = useRoute()
const store = useTournamentsStore()
const { detail, loading, error } = storeToRefs(store)

const names = computed(() => entryNames(detail.value?.entries ?? []))
const playerIds = computed(() => entryPlayerIds(detail.value?.entries ?? []))
const championId = computed(() => (detail.value?.champion == null ? undefined : playerIds.value[detail.value.champion]))
const teams = computed(() => entryTeams(detail.value?.entries ?? []))
const emblems = computed(() => entryEmblems(detail.value?.tournament.patchId ?? null, detail.value?.entries ?? []))
const groupLabels = computed(() => Object.keys(detail.value?.standings ?? {}).sort())
const groupMatches = (label: string) => (detail.value?.matches ?? []).filter((m) => m.stage === 'group' && m.groupLabel === label)
const finalLeague = computed(() => (detail.value?.matches ?? []).filter((m) => m.stage === 'final_league'))
// Without a final phase the league leader is the champion, so only the first row is highlighted.
const phase1Qualifiers = computed(() =>
  detail.value?.tournament.finalFormat === 'none' ? 1 : (detail.value?.tournament.qualifiersPerGroup ?? 0),
)
const hasPodium = computed(() => {
  const p = detail.value?.podium
  return !!p && (p.first !== null || p.second !== null || p.third !== null)
})

onMounted(() => store.loadDetail(Number(route.params.id)))
</script>

<template>
  <div>
    <div v-if="error" class="alert alert-danger" data-test="error">{{ error }}</div>
    <div v-if="loading && !detail" class="text-center py-3"><i class="fas fa-spinner fa-spin" /> Cargando...</div>

    <template v-if="detail">
      <div class="d-flex align-items-center mb-3">
        <h4 class="mb-0 mr-2" data-test="title">{{ detail.tournament.name }}</h4>
        <StatusBadge :status="detail.tournament.status" />
      </div>

      <div v-if="detail.champion !== null" class="alert alert-success" data-test="champion">
        <i class="fas fa-trophy mr-2" />Campeón: <strong><PlayerLink :name="nameOf(names, detail.champion)" :player-id="championId" /></strong>
      </div>

      <EmptyState v-if="detail.tournament.status === 'draft'" icon="fa-hourglass-half" message="El sorteo aún no se ha realizado." />

      <div v-for="label in groupLabels" :key="label" class="card" data-test="group">
        <div class="card-header"><h3 class="card-title">{{ phase1Title(detail.tournament.numGroups, label) }}</h3></div>
        <div class="card-body p-0">
          <StandingsTable :rows="detail.standings[label] ?? []" :names="names" :teams="teams" :player-ids="playerIds" :emblems="emblems" :qualifiers="phase1Qualifiers" />
        </div>
        <div class="card-footer"><FixtureList :matches="groupMatches(label)" :names="names" :teams="teams" :player-ids="playerIds" :emblems="emblems" /></div>
      </div>

      <div v-if="finalLeague.length || detail.finalStandings.length" class="card" data-test="final-league">
        <div class="card-header"><h3 class="card-title">Liguilla final</h3></div>
        <div class="card-body p-0">
          <StandingsTable :rows="detail.finalStandings" :names="names" :teams="teams" :player-ids="playerIds" :emblems="emblems" :qualifiers="1" />
        </div>
        <div class="card-footer"><FixtureList :matches="finalLeague" :names="names" :teams="teams" :player-ids="playerIds" :emblems="emblems" /></div>
      </div>

      <div v-if="detail.ties.length" class="card" data-test="knockout">
        <div class="card-header"><h3 class="card-title">Eliminatoria</h3></div>
        <div class="card-body"><BracketView :ties="detail.ties" :names="names" :teams="teams" :player-ids="playerIds" :emblems="emblems" /></div>
      </div>

      <div v-if="detail.thirdPlace" class="card" data-test="third-place">
        <div class="card-header"><h3 class="card-title">Tercer puesto</h3></div>
        <div class="card-body"><TieCard :tie="detail.thirdPlace" :names="names" :teams="teams" :player-ids="playerIds" :emblems="emblems" /></div>
      </div>

      <div v-if="hasPodium && detail.podium" class="card" data-test="podium">
        <div class="card-header"><h3 class="card-title">Podio</h3></div>
        <div class="card-body"><PodiumCard :podium="detail.podium" :names="names" :player-ids="playerIds" :emblems="emblems" /></div>
      </div>
    </template>
  </div>
</template>
