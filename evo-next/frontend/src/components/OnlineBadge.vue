<script setup lang="ts">
import { computed } from 'vue'
import { storeToRefs } from 'pinia'
import { useServerStatusStore } from '@/stores/serverStatus'

const { status, error } = storeToRefs(useServerStatusStore())

const TOOLTIP = 'Dato aproximado: el servidor lo actualiza cada ~60 s'
const title = computed(() => (error.value ? `No se pudo actualizar. ${TOOLTIP}` : TOOLTIP))
</script>

<template>
  <span v-if="status" class="badge mr-2" :class="error ? 'badge-secondary' : 'badge-light'" :title="title" data-test="online-badge">
    <i v-if="error" class="fas fa-exclamation-triangle text-warning" data-test="online-error" />
    <i v-else class="fas fa-circle text-success" data-test="online-dot" />
    <span data-test="online-count">{{ status.onlineUsers }} online</span>
  </span>
  <span v-else-if="error" class="badge badge-secondary mr-2" :title="title" data-test="online-badge">
    <i class="fas fa-exclamation-triangle text-warning" data-test="online-error" /> online
  </span>
  <span v-if="status?.maintenance" class="badge badge-warning mr-2" data-test="maintenance-badge">Mantenimiento</span>
</template>
