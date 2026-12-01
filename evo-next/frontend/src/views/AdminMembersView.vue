<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { storeToRefs } from 'pinia'
import type { Member, MemberFilter } from '@/api/adminTypes'
import EmptyState from '@/components/EmptyState.vue'
import MemberActionModal, { type ActionMode, type ActionPayload } from '@/components/MemberActionModal.vue'
import MemberTable from '@/components/MemberTable.vue'
import { useNotify } from '@/composables/useNotify'
import { useAuthStore } from '@/stores/auth'
import { useMembersStore } from '@/stores/members'

const TABS: Array<{ key: MemberFilter; label: string }> = [
  { key: 'pending', label: 'Pendientes' },
  { key: 'active', label: 'Activos' },
  { key: 'banned', label: 'Baneados' },
  { key: 'rejected', label: 'Rechazados' },
  { key: 'all', label: 'Todos' },
]

const auth = useAuthStore()
const store = useMembersStore()
const notify = useNotify()
const { filter, query, items, nextCursor, counts, loading, error } = storeToRefs(store)

const canApprove = computed(() => auth.can('players.approve'))
const canBan = computed(() => auth.can('players.ban'))

const search = ref(query.value)
const busy = ref(false)
const actionError = ref<string | null>(null)
const modal = ref<{ mode: ActionMode; member: Member } | null>(null)
const modalError = ref<string | null>(null)
let timer: ReturnType<typeof setTimeout> | undefined

function countOf(key: MemberFilter): number | null {
  if (!counts.value) return null
  if (key === 'all') return counts.value.pending + counts.value.active + counts.value.banned + counts.value.rejected
  return counts.value[key]
}

function onSearch(): void {
  clearTimeout(timer)
  timer = setTimeout(() => void store.setQuery(search.value), 300)
}

async function withBusy(task: () => Promise<string | null>): Promise<string | null> {
  busy.value = true
  try {
    return await task()
  } finally {
    busy.value = false
  }
}

async function runRow(task: () => Promise<string | null>, done?: string): Promise<void> {
  actionError.value = await withBusy(task)
  if (done && !actionError.value) void notify.success(done)
}

async function onUnban(m: Member): Promise<void> {
  const ok = await notify.confirm({ title: 'Desbanear jugador', text: `Se levantará el ban de ${m.name}.`, confirmText: 'Desbanear' })
  if (ok) await runRow(() => store.unban(m), 'Jugador desbaneado')
}

const DONE: Record<ActionMode, string> = { reject: 'Solicitud rechazada', ban: 'Jugador baneado', warn: 'Advertencia enviada' }

function openModal(mode: ActionMode, member: Member): void {
  modalError.value = null
  modal.value = { mode, member }
}

async function onModalSubmit(p: ActionPayload): Promise<void> {
  if (!modal.value) return
  const { mode, member } = modal.value
  const err = await withBusy(() => {
    if (mode === 'reject') return store.reject(member, p.reason)
    return mode === 'ban' ? store.ban(member, p) : store.warn(member, p)
  })
  modalError.value = err
  if (!err) {
    modal.value = null
    void notify.success(DONE[mode])
  }
}

onMounted(() => {
  if (!canApprove.value && filter.value === 'pending') filter.value = 'active'
  void store.load()
  void store.loadCounts()
})
onBeforeUnmount(() => clearTimeout(timer))
</script>

<template>
  <div>
    <div v-if="actionError" class="alert alert-danger" data-test="action-error">{{ actionError }}</div>
    <div class="card">
      <div class="card-header p-2">
        <ul class="nav nav-pills" role="tablist">
          <li v-for="t in TABS" :key="t.key" class="nav-item">
            <button type="button" class="nav-link btn btn-link" :class="{ active: filter === t.key }" role="tab" :aria-selected="filter === t.key" :data-test="`tab-${t.key}`" @click="store.setFilter(t.key)">
              {{ t.label }}
              <span v-if="countOf(t.key) !== null" class="badge badge-light ml-1" data-test="tab-count">{{ countOf(t.key) }}</span>
            </button>
          </li>
        </ul>
        <div class="card-tools mt-2 px-2">
          <input v-model="search" type="search" class="form-control form-control-sm" placeholder="Buscar jugador..." aria-label="Buscar jugador" data-test="search" @input="onSearch" />
        </div>
      </div>
      <div class="card-body p-0">
        <div v-if="error" class="alert alert-danger m-3" data-test="error">{{ error }}</div>
        <div class="table-responsive">
          <MemberTable
            v-if="items.length" :members="items" :can-approve="canApprove" :can-ban="canBan" :busy="busy"
            @approve="(m) => runRow(() => store.approve(m), 'Jugador aprobado')" @reject="(m) => openModal('reject', m)"
            @ban="(m) => openModal('ban', m)" @warn="(m) => openModal('warn', m)" @unban="onUnban"
          />
        </div>
        <EmptyState v-if="!items.length && !loading && !error" icon="fa-users" message="No hay miembros en esta vista." />
        <p v-if="loading" class="text-muted text-center my-3" data-test="loading">Cargando...</p>
      </div>
      <div v-if="nextCursor !== null" class="card-footer text-center">
        <button type="button" class="btn btn-default" :disabled="loading" data-test="load-more" @click="store.loadMore()">Cargar más</button>
      </div>
    </div>

    <MemberActionModal
      v-if="modal" :key="`${modal.mode}-${modal.member.id}`" :mode="modal.mode" :member="modal.member" :busy="busy" :error="modalError"
      @submit="onModalSubmit" @close="modal = null"
    />
  </div>
</template>
