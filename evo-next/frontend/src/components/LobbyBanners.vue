<script setup lang="ts">
import { computed } from 'vue'
import type { Lobby, RunningLobby } from '@/api/types'
import { differingPositions } from '@/utils/lobbyDiff'
import { lobbyTypeLabel } from '@/utils/lobbyType'
import { formatDate } from '@/utils/format'

const props = defineProps<{
  lobbies: Lobby[]
  running: RunningLobby[]
  pending: boolean
  restartConfigured: boolean
  runningStartedAt: string | null
  busy: boolean
  canRestart: boolean
}>()
const emit = defineEmits<{ apply: []; import: [] }>()

const diff = computed(() => differingPositions(props.lobbies, props.running))
const rows = computed(() => Array.from({ length: Math.max(props.lobbies.length, props.running.length) }, (_, i) => ({ n: i + 1, conf: props.lobbies[i], run: props.running[i] })))
const showImport = computed(() => props.lobbies.length === 0 && props.running.length > 0)
const describe = (l: { name: string; type: string } | undefined) => (l ? `${l.name} (${lobbyTypeLabel(l.type)})` : '-')
</script>

<template>
  <div>
    <div v-if="pending" class="alert alert-warning" data-test="pending-banner">
      <h5><i class="icon fas fa-exclamation-triangle" /> Cambios pendientes de aplicar</h5>
      <p class="mb-2">El servidor de juego solo lee los lobbies al arrancar: hay que reiniciarlo para que los cambios surtan efecto.</p>
      <div class="table-responsive bg-white mb-2">
        <table class="table table-sm mb-0" data-test="diff-table">
          <thead><tr><th>#</th><th>Configurado</th><th>En ejecución</th></tr></thead>
          <tbody>
            <tr v-for="r in rows" :key="r.n" :class="{ 'table-warning': diff.has(r.n) }" :data-test="diff.has(r.n) ? 'diff-row-changed' : 'diff-row'">
              <td>{{ r.n }}</td><td>{{ describe(r.conf) }}</td><td>{{ describe(r.run) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <button v-if="canRestart" type="button" class="btn btn-warning" :disabled="busy || !restartConfigured" data-test="apply" @click="emit('apply')">Aplicar cambios (reiniciar servidor)</button>
      <p v-else class="mb-0 small" data-test="needs-restart-permission">
        No tienes permiso para reiniciar el servidor: otro administrador debe aplicar los cambios.
      </p>
      <p v-if="canRestart && !restartConfigured" class="mt-2 mb-0 small" data-test="not-configured">
        El reinicio desde el panel no está configurado en el servidor: reinícialo manualmente para aplicar los cambios.
      </p>
    </div>

    <div v-if="showImport" class="alert alert-info" data-test="import-banner">
      <p class="mb-2">El servidor usa la configuración del archivo (yaml).</p>
      <button type="button" class="btn btn-info" :disabled="busy" data-test="import" @click="emit('import')">Importar lobbies actuales</button>
    </div>

    <p v-if="runningStartedAt" class="text-muted small" data-test="started-at">En ejecución desde {{ formatDate(runningStartedAt) }}</p>
  </div>
</template>
