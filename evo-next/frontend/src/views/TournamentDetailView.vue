<script setup lang="ts">
import EmptyState from '@/components/EmptyState.vue'
</script>

<template>
  <div class="card">
    <div class="card-header"><h3 class="card-title">Detalle del torneo</h3></div>
    <div class="card-body">
      <EmptyState icon="fa-sitemap" message="Grupos, calendario y cuadro aparecerán aquí." />
    </div>
  </div>
</template>
