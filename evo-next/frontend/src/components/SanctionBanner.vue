<script setup lang="ts">
import { computed } from 'vue'
import type { Sanction } from '@/api/profileTypes'
import { formatDay, isHttpUrl } from '@/utils/format'

const props = defineProps<{ sanction: Sanction }>()

const expiry = computed(() => (props.sanction.expiresAt ? `hasta el ${formatDay(props.sanction.expiresAt)}` : 'Permanente'))
const link = computed(() => (props.sanction.forumLink && isHttpUrl(props.sanction.forumLink) ? props.sanction.forumLink : null))
</script>

<template>
  <div class="alert alert-danger" data-test="sanction">
    <h5><i class="fas fa-ban mr-2" />Tu cuenta tiene una sanción activa</h5>
    <div>Motivo: {{ sanction.reason }}</div>
    <div>Duración: {{ expiry }}</div>
    <a v-if="link" :href="link" target="_blank" rel="noopener noreferrer">Ver detalle en el foro</a>
  </div>
</template>
