<script setup lang="ts">
import { onMounted } from 'vue'
import { storeToRefs } from 'pinia'
import EmptyState from '@/components/EmptyState.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import { useTournamentsStore } from '@/stores/tournaments'

const store = useTournamentsStore()
const { list, loading, error } = storeToRefs(store)

onMounted(() => store.loadList())
</script>

<template>
  <div class="card">
    <div class="card-header"><h3 class="card-title">Torneos</h3></div>
    <div class="card-body p-0">
      <div v-if="error" class="alert alert-danger m-3" data-test="error">{{ error }}</div>
      <div v-if="loading" class="text-center py-3"><i class="fas fa-spinner fa-spin" /> Cargando...</div>
      <div v-if="list.length" class="table-responsive">
        <table class="table table-hover mb-0">
          <thead><tr><th>Nombre</th><th>Estado</th><th class="text-right">Jugadores</th></tr></thead>
          <tbody>
            <tr v-for="t in list" :key="t.id" data-test="tournament-row">
              <td><RouterLink :to="`/tournaments/${t.id}`">{{ t.name }}</RouterLink>
                <span v-if="t.groupStage === false" class="badge badge-light border ml-2" data-test="format-tag">Eliminatorias directas</span>
              </td>
              <td><StatusBadge :status="t.status" /></td>
              <td class="text-right">{{ t.entryCount }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <EmptyState v-else-if="!loading && !error" icon="fa-trophy" message="No hay torneos disponibles por ahora." />
    </div>
  </div>
</template>
