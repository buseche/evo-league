<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { storeToRefs } from 'pinia'
import EmptyState from '@/components/EmptyState.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import { useNotify } from '@/composables/useNotify'
import { usePatchesStore } from '@/stores/patches'
import { useTournamentsStore } from '@/stores/tournaments'
import { toPayload, validateTournamentForm, type FormErrors, type TournamentFormInput } from '@/utils/tournamentForm'

const store = useTournamentsStore()
const { list, loading, error } = storeToRefs(store)
const patches = usePatchesStore()
const notify = useNotify()

const showForm = ref(false)
const errors = ref<FormErrors>({})
const form = reactive<TournamentFormInput>({ name: '', numGroups: 2, qualifiersPerGroup: 2, groupLegs: 1, startsAt: '', patchId: null })

async function submit(): Promise<void> {
  errors.value = validateTournamentForm(form)
  if (Object.keys(errors.value).length) return
  if (await store.create(toPayload(form))) {
    form.name = ''
    showForm.value = false
    void notify.success('Torneo creado')
  }
}

async function onDelete(id: number): Promise<void> {
  const ok = await notify.confirm({
    title: 'Eliminar torneo',
    text: 'Se eliminará este torneo borrador.',
    confirmText: 'Eliminar',
    danger: true,
  })
  if (ok && (await store.remove(id))) void notify.success('Torneo eliminado')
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

      <form v-if="showForm" class="card-body border-bottom" data-test="form" novalidate @submit.prevent="submit">
        <div class="form-group">
          <label for="t-name">Nombre</label>
          <input id="t-name" v-model="form.name" class="form-control" :class="{ 'is-invalid': errors.name }" data-test="name" />
          <div v-if="errors.name" class="invalid-feedback" data-test="err-name">{{ errors.name }}</div>
        </div>
        <div class="form-row">
          <div class="form-group col-md-3">
            <label for="t-groups">Grupos</label>
            <input id="t-groups" v-model.number="form.numGroups" type="number" class="form-control" :class="{ 'is-invalid': errors.numGroups }" data-test="num-groups" />
            <div v-if="errors.numGroups" class="invalid-feedback" data-test="err-groups">{{ errors.numGroups }}</div>
          </div>
          <div class="form-group col-md-3">
            <label for="t-q">Clasificados por grupo</label>
            <input id="t-q" v-model.number="form.qualifiersPerGroup" type="number" class="form-control" :class="{ 'is-invalid': errors.qualifiersPerGroup }" data-test="qualifiers" />
            <div v-if="errors.qualifiersPerGroup" class="invalid-feedback" data-test="err-qualifiers">{{ errors.qualifiersPerGroup }}</div>
          </div>
          <div class="form-group col-md-3">
            <label for="t-legs">Partidos por cruce</label>
            <select id="t-legs" v-model.number="form.groupLegs" class="form-control" data-test="legs">
              <option :value="1">Solo ida</option>
              <option :value="2">Ida y vuelta</option>
            </select>
          </div>
          <div class="form-group col-md-3">
            <label for="t-start">Inicio (opcional)</label>
            <input id="t-start" v-model="form.startsAt" type="datetime-local" class="form-control" />
          </div>
        </div>
        <div class="form-group">
          <label for="t-patch">Parche (opcional)</label>
          <select id="t-patch" v-model="form.patchId" class="form-control" data-test="patch">
            <option :value="null">Sin parche</option>
            <option v-for="p in patches.list" :key="p.id" :value="p.id">{{ p.name }}</option>
          </select>
        </div>
        <button type="submit" class="btn btn-success" data-test="submit" :disabled="loading">Crear</button>
      </form>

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
                  <button v-if="t.status === 'draft'" type="button" class="btn btn-sm btn-outline-danger ml-1" @click="onDelete(t.id)">Eliminar</button>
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
