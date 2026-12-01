<script setup lang="ts">
import { onMounted } from 'vue'
import { storeToRefs } from 'pinia'
import EmptyState from '@/components/EmptyState.vue'
import MatchTable from '@/components/MatchTable.vue'
import { usePlayerStore } from '@/stores/player'

const store = usePlayerStore()
const { matches, loading, error, hasMore } = storeToRefs(store)

onMounted(() => store.loadFirst())
</script>

<template>
  <div class="card">
    <div class="card-header"><h3 class="card-title">Historial de partidos</h3></div>
    <div class="card-body p-0">
      <div v-if="error" class="alert alert-danger m-3" data-test="error">
        {{ error }}
        <button
          type="button"
          class="btn btn-sm btn-outline-light ml-2"
          data-test="retry"
          @click="matches.length ? store.loadMore() : store.loadFirst()"
        >
          Reintentar
        </button>
      </div>
      <MatchTable v-if="matches.length" :matches="matches" />
      <EmptyState
        v-else-if="!loading && !error"
        icon="fa-history"
        message="Todavía no hay partidos registrados."
      />
      <div v-if="loading" class="text-center py-3" data-test="spinner">
        <i class="fas fa-spinner fa-spin" /> Cargando...
      </div>
    </div>
    <div v-if="hasMore && !loading" class="card-footer text-center">
      <button type="button" class="btn btn-primary" data-test="load-more" @click="store.loadMore()">
        Cargar más
      </button>
    </div>
  </div>
</template>
