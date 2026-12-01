<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { ApiError } from '@/api/client'
import { fetchAudit } from '@/api/roles'
import type { AuditEntry } from '@/api/adminTypes'
import EmptyState from '@/components/EmptyState.vue'
import { formatDate } from '@/utils/format'
import { auditActionLabel } from '@/utils/permissions'

const items = ref<AuditEntry[]>([])
const nextCursor = ref<number | null>(null)
const loading = ref(false)
const error = ref<string | null>(null)

async function load(cursor: number | null): Promise<void> {
  loading.value = true
  error.value = null
  try {
    const page = await fetchAudit(cursor)
    items.value = cursor === null ? page.items : [...items.value, ...page.items]
    nextCursor.value = page.nextCursor
  } catch (e) {
    error.value = e instanceof ApiError ? e.detail : 'Error inesperado'
  } finally {
    loading.value = false
  }
}

function detailsText(d: unknown): string {
  if (d == null || d === '') return ''
  return typeof d === 'string' ? d : JSON.stringify(d)
}

onMounted(() => load(null))
</script>

<template>
  <div>
    <div v-if="error" class="alert alert-danger" data-test="error">{{ error }}</div>
    <div class="card">
      <div class="card-body p-0">
        <div v-if="items.length" class="table-responsive">
          <table class="table table-sm table-hover mb-0" data-test="audit-table">
            <thead><tr><th>Fecha</th><th>Autor</th><th>Acción</th><th>Objetivo</th><th>Detalle</th></tr></thead>
            <tbody>
              <tr v-for="e in items" :key="e.id" data-test="audit-row">
                <td class="text-nowrap">{{ formatDate(e.createdAt) }}</td>
                <td>{{ e.actorName ?? 'Sistema' }}</td>
                <td data-test="action">{{ auditActionLabel(e.action) }}</td>
                <td>{{ e.targetName ?? '-' }}</td>
                <td class="small text-muted">{{ detailsText(e.details) }}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <EmptyState v-else-if="!loading && !error" icon="fa-history" message="Aún no hay actividad registrada." />
      </div>
      <div v-if="nextCursor !== null" class="card-footer text-center">
        <button type="button" class="btn btn-default" :disabled="loading" data-test="load-more" @click="load(nextCursor)">Cargar más</button>
      </div>
    </div>
  </div>
</template>
