<script setup lang="ts">
import EmptyState from '@/components/EmptyState.vue'
</script>

<template>
  <div class="card">
    <div class="card-header"><h3 class="card-title">Mis partidos y torneos</h3></div>
    <div class="card-body">
      <EmptyState icon="fa-futbol" message="Aquí verás tus últimos partidos y torneos activos." />
    </div>
  </div>
</template>
