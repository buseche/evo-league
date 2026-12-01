<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { storeToRefs } from 'pinia'
import EmptyState from '@/components/EmptyState.vue'
import MatchTable from '@/components/MatchTable.vue'
import StatBox from '@/components/StatBox.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import { usePlayerStore } from '@/stores/player'
import { useTournamentsStore } from '@/stores/tournaments'
import { formatSigned, signedClass } from '@/utils/format'

const store = usePlayerStore()
const { profiles, summary, matches, loading, error } = storeToRefs(store)

const tournaments = useTournamentsStore()
const { myTournaments } = storeToRefs(tournaments)

const goalDiff = computed(() => (summary.value ? summary.value.goalsFor - summary.value.goalsAgainst : 0))

onMounted(() => {
  void store.loadDashboard()
  void tournaments.loadMine()
})
</script>

<template>
  <div>
    <div v-if="error" class="alert alert-danger" data-test="error">
      {{ error }}
      <button type="button" class="btn btn-sm btn-outline-light ml-2" data-test="retry" @click="store.loadDashboard()">
        Reintentar
      </button>
    </div>
    <div v-if="loading" class="text-center py-3"><i class="fas fa-spinner fa-spin" /> Cargando...</div>

    <div v-if="summary" class="row">
      <StatBox label="Jugados" :value="summary.played" icon="fa-futbol" color="bg-info" />
      <StatBox label="Ganados" :value="summary.won" icon="fa-trophy" color="bg-success" />
      <StatBox label="Empatados" :value="summary.drawn" icon="fa-equals" color="bg-warning" />
      <StatBox label="Perdidos" :value="summary.lost" icon="fa-times" color="bg-danger" />
      <StatBox label="Goles (GF-GC)" :value="`${summary.goalsFor}-${summary.goalsAgainst}`" icon="fa-bullseye" color="bg-primary" />
      <div class="col-6 col-md-4 col-lg-2">
        <div class="info-box">
          <span class="info-box-icon bg-secondary"><i class="fas fa-balance-scale" /></span>
          <div class="info-box-content">
            <span class="info-box-text">Dif. de goles</span>
            <span class="info-box-number" :class="signedClass(goalDiff)" data-test="goal-diff">{{ formatSigned(goalDiff) }}</span>
          </div>
        </div>
      </div>
    </div>

    <div class="card">
      <div class="card-header"><h3 class="card-title">Mis perfiles</h3></div>
      <div class="card-body p-0" data-test="profiles">
        <div v-if="profiles.length" class="table-responsive">
          <table class="table mb-0">
            <thead>
              <tr><th>Nombre</th><th class="text-right">Rating</th><th class="text-right">Puntos</th><th class="text-right">Ranking</th></tr>
            </thead>
            <tbody>
              <tr v-for="p in profiles" :key="p.id">
                <td>{{ p.name }}</td>
                <td class="text-right">{{ p.rating }}</td>
                <td class="text-right">{{ p.points }}</td>
                <td class="text-right">#{{ p.rank }}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <EmptyState v-else-if="!loading" icon="fa-user" message="Todavía no tienes perfiles de jugador." />
      </div>
    </div>

    <div class="card">
      <div class="card-header">
        <h3 class="card-title">Mis torneos</h3>
        <div class="card-tools"><RouterLink to="/tournaments" class="btn btn-tool">Ver todos</RouterLink></div>
      </div>
      <div class="card-body p-0" data-test="my-tournaments">
        <ul v-if="myTournaments.length" class="list-group list-group-flush">
          <li v-for="t in myTournaments" :key="t.id" class="list-group-item d-flex justify-content-between" data-test="my-tournament">
            <RouterLink :to="`/tournaments/${t.id}`">{{ t.name }}<span v-if="t.groupLabel" class="text-muted"> - Grupo {{ t.groupLabel }}</span></RouterLink>
            <StatusBadge :status="t.status" />
          </li>
        </ul>
        <EmptyState v-else-if="!loading" icon="fa-trophy" message="No participas en ningún torneo." />
      </div>
    </div>

    <div class="card">
      <div class="card-header">
        <h3 class="card-title">Últimos partidos</h3>
        <div class="card-tools"><RouterLink to="/matches" class="btn btn-tool">Ver todos</RouterLink></div>
      </div>
      <div class="card-body p-0">
        <MatchTable v-if="matches.length" :matches="matches" />
        <EmptyState v-else-if="!loading" icon="fa-futbol" message="Todavía no hay partidos registrados." />
      </div>
    </div>
  </div>
</template>
