<script setup lang="ts">
import EmptyState from '@/components/EmptyState.vue'
</script>

<template>
  <div class="card">
    <div class="card-header"><h3 class="card-title">Administración de torneos</h3></div>
    <div class="card-body">
      <EmptyState icon="fa-cogs" message="Aún no has creado ningún torneo." />
    </div>
  </div>
</template>
