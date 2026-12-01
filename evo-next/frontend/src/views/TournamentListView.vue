<script setup lang="ts">
import EmptyState from '@/components/EmptyState.vue'
</script>

<template>
  <div class="card">
    <div class="card-header"><h3 class="card-title">Torneos</h3></div>
    <div class="card-body">
      <EmptyState icon="fa-trophy" message="No hay torneos disponibles por ahora." />
    </div>
  </div>
</template>
