<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { storeToRefs } from 'pinia'
import { useNotify } from '@/composables/useNotify'
import { useEmblemsStore } from '@/stores/emblems'
import { usePatchesStore } from '@/stores/patches'
import { EMBLEM_CREDIT, EMBLEM_SOURCE_URL } from '@/utils/emblem'
import { validateTeamEdit } from '@/utils/patchTeams'
import Emblem from './Emblem.vue'
import EmblemImportModal from './EmblemImportModal.vue'

const props = defineProps<{ patchId: number }>()

const store = usePatchesStore()
const emblems = useEmblemsStore()
const notify = useNotify()
const importing = ref(false)
const { teamsByPatch, teamError, savingTeam } = storeToRefs(store)

type KindFilter = 'all' | 'club' | 'national'
const kind = ref<KindFilter>('all')
const text = ref('')
const editing = ref<number | null>(null)
const name = ref('')
const abbr = ref('')
const localError = ref<string | null>(null)

const teams = computed(() => teamsByPatch.value[props.patchId] ?? [])
const visible = computed(() => {
  const q = text.value.trim().toLowerCase()
  return teams.value.filter((t) => (kind.value === 'all' || t.kind === kind.value) && (!q || `${t.abbr} ${t.name}`.toLowerCase().includes(q)))
})
const showNationalHelp = computed(() => kind.value !== 'club' && teams.value.some((t) => t.kind === 'national'))
const hasAnyEmblem = computed(() => teams.value.some((t) => t.hasEmblem))
const errorText = computed(() => localError.value ?? teamError.value)

function startEdit(index: number, current: { name: string; abbr: string }): void {
  store.clearTeamError()
  localError.value = null
  editing.value = index
  name.value = current.name
  abbr.value = current.abbr
}

function cancel(): void {
  store.clearTeamError()
  localError.value = null
  editing.value = null
}

async function save(index: number): Promise<void> {
  const check = validateTeamEdit(name.value, abbr.value)
  localError.value = check.error
  if (check.error || !check.value) return
  if (await store.renameTeam(props.patchId, index, check.value)) {
    editing.value = null
    void notify.success('Equipo renombrado')
  }
}

async function removeEmblem(index: number, teamName: string): Promise<void> {
  const ok = await notify.confirm({ title: 'Quitar emblema', text: `Se quitará el emblema de ${teamName}.`, confirmText: 'Quitar', danger: true })
  if (!ok) return
  if (await emblems.remove(props.patchId, index)) void notify.success('Emblema quitado')
  else void notify.error(emblems.error ?? 'No se pudo quitar el emblema')
}

onMounted(() => store.loadTeams(props.patchId))
</script>

<template>
  <div class="p-3" data-test="teams-panel">
    <div class="form-inline mb-2">
      <select v-model="kind" class="form-control form-control-sm mr-2" data-test="kind-filter">
        <option value="all">Todos</option>
        <option value="club">Clubes</option>
        <option value="national">Selecciones</option>
      </select>
      <input v-model="text" class="form-control form-control-sm mr-2" placeholder="Filtrar por nombre o abreviatura" data-test="text-filter" />
      <button type="button" class="btn btn-sm btn-outline-primary ml-auto" data-test="import-emblems" @click="importing = true">
        <i class="fas fa-images mr-1" />Importar emblemas
      </button>
    </div>
    <p v-if="hasAnyEmblem" class="text-muted small mb-2" data-test="emblem-credit">
      <a :href="EMBLEM_SOURCE_URL" target="_blank" rel="noopener noreferrer">{{ EMBLEM_CREDIT }}</a>
    </p>
    <p v-if="showNationalHelp" class="text-muted small mb-2" data-test="national-help">
      Los nombres de selecciones no vienen en el option file; revisa y renombra las que el parche reutiliza.
    </p>
    <div class="table-responsive">
      <table class="table table-sm mb-0">
        <thead><tr><th>#</th><th /><th>Abr.</th><th>Nombre</th><th>Tipo</th><th /></tr></thead>
        <tbody>
          <tr v-for="t in visible" :key="t.index" data-test="team-row">
            <template v-if="editing === t.index">
              <td>{{ t.index }}</td>
              <td />
              <td><input v-model="abbr" class="form-control form-control-sm" style="width: 90px" maxlength="16" data-test="edit-abbr" /></td>
              <td><input v-model="name" class="form-control form-control-sm" maxlength="96" data-test="edit-name" /></td>
              <td />
              <td class="text-right text-nowrap">
                <div v-if="errorText" class="text-danger small mb-1" data-test="err-edit">{{ errorText }}</div>
                <button type="button" class="btn btn-sm btn-primary mr-1" :disabled="savingTeam" data-test="save" @click="save(t.index)">Guardar</button>
                <button type="button" class="btn btn-sm btn-outline-secondary" :disabled="savingTeam" data-test="cancel" @click="cancel">Cancelar</button>
              </td>
            </template>
            <template v-else>
              <td>{{ t.index }}</td>
              <td><Emblem :patch-id="patchId" :team-index="t.index" :version="t.emblemVersion" :name="t.name" /></td>
              <td>{{ t.abbr }}</td>
              <td>
                {{ t.name }}
                <span v-if="t.renamed" class="badge badge-info ml-1" data-test="badge-renamed">editado</span>
              </td>
              <td><span class="badge" :class="t.kind === 'club' ? 'badge-secondary' : 'badge-primary'">{{ t.kind === 'club' ? 'club' : 'selección' }}</span></td>
              <td class="text-right text-nowrap">
                <button v-if="t.hasEmblem" type="button" class="btn btn-sm btn-outline-secondary mr-1" title="Quitar emblema" aria-label="Quitar emblema" data-test="remove-emblem" @click="removeEmblem(t.index, t.name)"><i class="fas fa-image" /></button>
                <button type="button" class="btn btn-sm btn-outline-secondary" title="Editar" data-test="edit" @click="startEdit(t.index, t)"><i class="fas fa-pencil-alt" /></button>
              </td>
            </template>
          </tr>
        </tbody>
      </table>
    </div>
    <EmblemImportModal v-if="importing" :patch-id="patchId" @close="importing = false" />
  </div>
</template>
