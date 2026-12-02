<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useRoute } from 'vue-router'
import { storeToRefs } from 'pinia'
import BracketView from '@/components/BracketView.vue'
import EmptyState from '@/components/EmptyState.vue'
import FixtureList from '@/components/FixtureList.vue'
import StandingsTable from '@/components/StandingsTable.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import { useTournamentsStore } from '@/stores/tournaments'
import { entryNames, entryPlayerIds, entryTeams, nameOf } from '@/utils/tournament'

const route = useRoute()
const store = useTournamentsStore()
const { detail, loading, error } = storeToRefs(store)

const names = computed(() => entryNames(detail.value?.entries ?? []))
const playerIds = computed(() => entryPlayerIds(detail.value?.entries ?? []))
const teams = computed(() => entryTeams(detail.value?.entries ?? []))
const groupLabels = computed(() => Object.keys(detail.value?.standings ?? {}).sort())
const groupMatches = (label: string) => (detail.value?.matches ?? []).filter((m) => m.stage === 'group' && m.groupLabel === label)
const knockout = computed(() => (detail.value?.matches ?? []).filter((m) => m.stage === 'knockout'))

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
        <i class="fas fa-trophy mr-2" />Campeón: <strong>{{ nameOf(names, detail.champion) }}</strong>
      </div>

      <EmptyState v-if="detail.tournament.status === 'draft'" icon="fa-hourglass-half" message="El sorteo aún no se ha realizado." />

      <div v-for="label in groupLabels" :key="label" class="card" data-test="group">
        <div class="card-header"><h3 class="card-title">Grupo {{ label }}</h3></div>
        <div class="card-body p-0">
          <StandingsTable :rows="detail.standings[label] ?? []" :names="names" :teams="teams" :player-ids="playerIds" :qualifiers="detail.tournament.qualifiersPerGroup" />
        </div>
        <div class="card-footer"><FixtureList :matches="groupMatches(label)" :names="names" :teams="teams" :player-ids="playerIds" /></div>
      </div>

      <div v-if="knockout.length" class="card" data-test="knockout">
        <div class="card-header"><h3 class="card-title">Eliminatoria</h3></div>
        <div class="card-body"><BracketView :matches="knockout" :names="names" :teams="teams" :player-ids="playerIds" /></div>
      </div>
    </template>
  </div>
</template>
