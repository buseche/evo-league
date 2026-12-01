<script setup lang="ts">
import EmptyState from '@/components/EmptyState.vue'
</script>

<template>
  <div class="card">
    <div class="card-header"><h3 class="card-title">Historial de partidos</h3></div>
    <div class="card-body">
      <EmptyState icon="fa-history" message="Todavía no hay partidos registrados." />
    </div>
  </div>
</template>
