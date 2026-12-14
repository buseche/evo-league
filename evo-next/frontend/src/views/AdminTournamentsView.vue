<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { storeToRefs } from 'pinia'
import EmptyState from '@/components/EmptyState.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import TournamentForm from '@/components/TournamentForm.vue'
import { useNotify } from '@/composables/useNotify'
import { usePatchesStore } from '@/stores/patches'
import { useTournamentsStore } from '@/stores/tournaments'
import { toPayload, type TournamentFormInput } from '@/utils/tournamentForm'

const store = useTournamentsStore()
const { list, loading, error } = storeToRefs(store)
const patches = usePatchesStore()
const notify = useNotify()

const showForm = ref(false)

async function submit(form: TournamentFormInput): Promise<void> {
  if (await store.create(toPayload(form))) {
    showForm.value = false
    void notify.success('Torneo creado')
  }
}

async function onDelete(id: number): Promise<void> {
  const ok = await notify.confirm({
    title: 'Eliminar torneo',
    text: 'Se eliminará el torneo completo: jugadores, grupos, partidos y resultados. Esta acción no se puede deshacer.',
    confirmText: 'Eliminar',
    danger: true,
  })
  if (ok && (await store.remove(id))) void notify.success('Torneo eliminado')
}

async function onReset(id: number): Promise<void> {
  const ok = await notify.confirm({
    title: 'Volver a borrador',
    text: 'Se perderán los grupos, partidos y resultados del torneo. Se conservarán la configuración y los jugadores inscritos.',
    confirmText: 'Volver a borrador',
    danger: true,
  })
  if (ok && (await store.reset(id))) {
    await store.loadList()
    void notify.success('Torneo devuelto a borrador')
  }
}

onMounted(() => {
  store.loadList()
  patches.load()
})
</script>

<template>
  <div>
    <div v-if="error" class="alert alert-danger" data-test="error">{{ error }}</div>

    <div class="card">
      <div class="card-header">
        <h3 class="card-title">Torneos</h3>
        <div class="card-tools">
          <button type="button" class="btn btn-sm btn-primary" data-test="toggle-form" @click="showForm = !showForm">Nuevo torneo</button>
        </div>
      </div>

      <TournamentForm v-if="showForm" :loading="loading" @submit="submit" />

      <div class="card-body p-0">
        <div v-if="list.length" class="table-responsive">
          <table class="table table-hover mb-0">
            <thead><tr><th>Nombre</th><th>Estado</th><th>Parche</th><th class="text-right">Jugadores</th><th /></tr></thead>
            <tbody>
              <tr v-for="t in list" :key="t.id" data-test="tournament-row">
                <td>{{ t.name }}</td>
                <td><StatusBadge :status="t.status" /></td>
                <td class="text-muted">{{ t.patchName ?? '-' }}</td>
                <td class="text-right">{{ t.entryCount }}</td>
                <td class="text-right">
                  <RouterLink :to="`/admin/tournaments/${t.id}`" class="btn btn-sm btn-outline-primary">Gestionar</RouterLink>
                  <button v-if="t.status !== 'draft'" type="button" class="btn btn-sm btn-outline-warning ml-1" data-test="reset" @click="onReset(t.id)">Volver a borrador</button>
                  <button type="button" class="btn btn-sm btn-outline-danger ml-1" data-test="delete" @click="onDelete(t.id)">Eliminar</button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <EmptyState v-else-if="!loading" icon="fa-cogs" message="Aún no has creado ningún torneo." />
      </div>
    </div>
  </div>
</template>
