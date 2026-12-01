<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { storeToRefs } from 'pinia'
import type { Lobby, LobbyInput } from '@/api/types'
import EmptyState from '@/components/EmptyState.vue'
import LobbyBanners from '@/components/LobbyBanners.vue'
import LobbyForm from '@/components/LobbyForm.vue'
import LobbyList from '@/components/LobbyList.vue'
import RestartConfirmModal from '@/components/RestartConfirmModal.vue'
import { useNotify } from '@/composables/useNotify'
import { useAuthStore } from '@/stores/auth'
import { useLobbiesStore } from '@/stores/lobbies'
import { useServerStatusStore } from '@/stores/serverStatus'

const auth = useAuthStore()
const store = useLobbiesStore()
const { lobbies, running, pending, restartConfigured, runningStartedAt, loading, saving, error, restarting, restartOutcome } = storeToRefs(store)
const serverStatus = useServerStatusStore()
const notify = useNotify()

// `undefined` = form closed, `null` = creating, Lobby = editing.
const editing = ref<Lobby | null | undefined>(undefined)
const formError = ref<string | null>(null)
const showModal = ref(false)
const onlineUsers = ref<number | null>(null)

const openForm = (l: Lobby | null) => {
  formError.value = null
  store.clearError()
  editing.value = l
}

async function onSave(input: LobbyInput): Promise<void> {
  const target = editing.value
  const ok = target ? await store.update(target.id, input) : await store.create(input)
  if (ok) {
    editing.value = undefined
    void notify.success(target ? 'Lobby actualizado' : 'Lobby creado')
  } else formError.value = error.value
}

async function onDelete(l: Lobby): Promise<void> {
  const ok = await notify.confirm({
    title: 'Eliminar lobby',
    text: `Se eliminará el lobby "${l.name}".`,
    confirmText: 'Eliminar',
    danger: true,
  })
  if (ok && (await store.remove(l.id))) void notify.success('Lobby eliminado')
}

async function onImport(): Promise<void> {
  if (await store.importRunning()) void notify.success('Lobbies importados')
}

async function openModal(): Promise<void> {
  await serverStatus.fetchStatus()
  onlineUsers.value = serverStatus.error && !serverStatus.status ? null : (serverStatus.status?.onlineUsers ?? null)
  showModal.value = true
}

async function confirmRestart(): Promise<void> {
  showModal.value = false
  await store.restart(true)
}

// The store flips `restarting` only once the server accepted the restart request.
watch(restarting, (on) => {
  if (on) void notify.info('Reiniciando el servidor...')
})

onMounted(() => store.load())
// A pending wait must not keep polling after leaving the page.
onBeforeUnmount(() => store.stopPolling())
</script>

<template>
  <div>
    <div v-if="error && editing === undefined" class="alert alert-danger" data-test="error">{{ error }}</div>

    <div v-if="restarting" class="alert alert-info" data-test="restarting">
      <i class="fas fa-sync fa-spin mr-1" /> Reiniciando servidor...
    </div>
    <div v-else-if="restartOutcome === 'success'" class="alert alert-success" data-test="restart-success">El servidor se reinició y ya usa la configuración de lobbies actual.</div>
    <div v-else-if="restartOutcome === 'timeout'" class="alert alert-warning" data-test="restart-timeout">
      El servidor no respondió con la nueva configuración en 90 segundos. Revisa que el servidor de juego esté en marcha y recarga la página.
    </div>

    <LobbyBanners
      :lobbies="lobbies" :running="running" :pending="pending" :restart-configured="restartConfigured"
      :running-started-at="runningStartedAt" :busy="saving || restarting" :can-restart="auth.can('server.restart')"
      @apply="openModal" @import="onImport"
    />

    <div class="card">
      <div class="card-header">
        <h3 class="card-title">Lobbies</h3>
        <div class="card-tools"><button type="button" class="btn btn-sm btn-success" data-test="new" @click="openForm(null)">Nuevo lobby</button></div>
      </div>
      <div v-if="editing !== undefined" class="card-body border-bottom" data-test="form-panel">
        <LobbyForm :key="editing?.id ?? 'new'" :lobby="editing" :saving="saving" :error="formError" @save="onSave" @cancel="editing = undefined" />
      </div>
      <div class="card-body p-0">
        <LobbyList v-if="lobbies.length" :lobbies="lobbies" :busy="saving || restarting" @move="(id, d) => store.reorder(id, d)" @edit="openForm" @remove="onDelete" />
        <EmptyState v-else-if="!loading" icon="fa-door-open" message="Aún no hay lobbies configurados." />
      </div>
    </div>

    <RestartConfirmModal v-if="showModal" :online-users="onlineUsers" @confirm="confirmRestart" @cancel="showModal = false" />
  </div>
</template>
