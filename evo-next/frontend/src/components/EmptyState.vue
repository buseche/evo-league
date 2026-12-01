<script setup lang="ts">
defineProps<{ icon: string; message: string }>()
</script>

<template>
  <div class="text-center text-muted py-4">
    <i class="fas fa-3x mb-3" :class="icon" />
    <p class="mb-0">{{ message }}</p>
  </div>
</template>
