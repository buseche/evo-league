<script setup lang="ts">
import EmptyState from '@/components/EmptyState.vue'
</script>

<template>
  <div class="card">
    <div class="card-header"><h3 class="card-title">Página no encontrada</h3></div>
    <div class="card-body">
      <EmptyState icon="fa-compass" message="La página que buscas no existe." />
    </div>
  </div>
</template>
