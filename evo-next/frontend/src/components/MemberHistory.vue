<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { ApiError } from '@/api/client'
import { fetchMemberHistory } from '@/api/members'
import type { HistoryEntry } from '@/api/adminTypes'
import { formatDay, isHttpUrl } from '@/utils/format'

const props = defineProps<{ memberId: number }>()

const TYPE_LABEL: Record<HistoryEntry['type'], string> = { W: 'Advertencia', B: 'Baneo', I: 'Incidencia' }

const items = ref<HistoryEntry[]>([])
const loading = ref(true)
const error = ref<string | null>(null)

onMounted(async () => {
  try {
    items.value = await fetchMemberHistory(props.memberId)
  } catch (e) {
    error.value = e instanceof ApiError ? e.detail : 'Error inesperado'
  } finally {
    loading.value = false
  }
})
</script>

<template>
  <div data-test="history">
    <p v-if="loading" class="text-muted mb-0">Cargando historial...</p>
    <div v-else-if="error" class="alert alert-danger mb-0" data-test="history-error">{{ error }}</div>
    <p v-else-if="!items.length" class="text-muted mb-0" data-test="history-empty">Sin sanciones registradas.</p>
    <table v-else class="table table-sm mb-0">
      <thead><tr><th>Tipo</th><th>Motivo</th><th>Fecha</th><th>Vence</th><th>Estado</th></tr></thead>
      <tbody>
        <tr v-for="h in items" :key="h.id" data-test="history-row">
          <td>{{ TYPE_LABEL[h.type] }}</td>
          <td>
            {{ h.reason }}
            <a v-if="h.forumLink && isHttpUrl(h.forumLink)" :href="h.forumLink" target="_blank" rel="noopener noreferrer">foro</a>
          </td>
          <td>{{ formatDay(h.createdAt) }}</td>
          <td>{{ h.expiresAt ? formatDay(h.expiresAt) : '-' }}</td>
          <td><span class="badge" :class="h.active ? 'badge-danger' : 'badge-secondary'">{{ h.active ? 'Activa' : 'Inactiva' }}</span></td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
