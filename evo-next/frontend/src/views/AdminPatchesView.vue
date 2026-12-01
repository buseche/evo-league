<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { storeToRefs } from 'pinia'
import type { PatchFormat } from '@/api/types'
import EmptyState from '@/components/EmptyState.vue'
import PatchTeamsPanel from '@/components/PatchTeamsPanel.vue'
import { useNotify } from '@/composables/useNotify'
import { usePatchesStore } from '@/stores/patches'
import { defaultName, detectFormat, FORMAT_LABEL, isValidHash, MAX_PATCH_BYTES } from '@/utils/patchImport'
import { formatDate } from '@/utils/format'

const store = usePatchesStore()
const notify = useNotify()
const { list, preview, loading, error } = storeToRefs(store)

const file = ref<File | null>(null)
const format = ref<PatchFormat>('of')
const name = ref('')
const hash = ref('')
const fileError = ref<string | null>(null)
// Import only unlocks for the exact file/format/name/hash that was previewed.
const previewedKey = ref<string | null>(null)
const openTeams = ref<number | null>(null)

const trimmedHash = computed(() => hash.value.trim())
const hashInvalid = computed(() => !isValidHash(trimmedHash.value))
const currentKey = () => `${file.value?.name}|${file.value?.size}|${format.value}`
const canPreview = computed(() => !!file.value && !loading.value)
const canImport = computed(() => !!preview.value && previewedKey.value === currentKey() && !!name.value.trim() && !hashInvalid.value && !loading.value)

function onFile(e: Event): void {
  const picked = (e.target as HTMLInputElement).files?.[0] ?? null
  store.clearPreview()
  previewedKey.value = null
  fileError.value = null
  file.value = null
  if (!picked) return
  if (picked.size > MAX_PATCH_BYTES) {
    fileError.value = 'El archivo supera el límite de 5 MB'
    return
  }
  file.value = picked
  format.value = detectFormat(picked.name)
  name.value = defaultName(picked.name)
}

function onFormat(): void {
  store.clearPreview()
  previewedKey.value = null
}

async function doPreview(): Promise<void> {
  if (!file.value) return
  const key = currentKey()
  if (await store.runPreview(await file.value.arrayBuffer(), format.value)) previewedKey.value = key
}

async function doImport(): Promise<void> {
  if (!file.value || !canImport.value) return
  const params = { format: format.value, name: name.value.trim(), ...(trimmedHash.value ? { sixPatchHash: trimmedHash.value } : {}) }
  if (await store.importFile(await file.value.arrayBuffer(), params)) {
    store.clearPreview()
    previewedKey.value = null
    file.value = null
    name.value = ''
    hash.value = ''
    void notify.success('Parche importado')
  }
}

const toggleTeams = (id: number) => {
  openTeams.value = openTeams.value === id ? null : id
}

async function onDelete(id: number, patchName: string): Promise<void> {
  const ok = await notify.confirm({
    title: 'Eliminar parche',
    text: `Se eliminará el parche "${patchName}".`,
    confirmText: 'Eliminar',
    danger: true,
  })
  if (ok && (await store.remove(id))) void notify.success('Parche eliminado')
}

onMounted(() => store.load())
</script>

<template>
  <div>
    <div v-if="error" class="alert alert-danger" data-test="error">{{ error }}</div>

    <div class="card">
      <div class="card-header"><h3 class="card-title">Parches importados</h3></div>
      <div class="card-body p-0">
        <div v-if="list.length" class="table-responsive">
          <table class="table table-hover mb-0">
            <thead><tr><th>Nombre</th><th>Hash</th><th class="text-right">Equipos</th><th class="text-right">Jugadores</th><th>Importado</th><th /></tr></thead>
            <tbody>
              <template v-for="p in list" :key="p.id">
              <tr data-test="patch-row">
                <td>{{ p.name }}</td>
                <td><code v-if="p.sixPatchHash">{{ p.sixPatchHash }}</code><span v-else class="text-muted">-</span></td>
                <td class="text-right">{{ p.teamCount }}</td>
                <td class="text-right">{{ p.playerCount }}</td>
                <td class="text-nowrap">{{ formatDate(p.importedAt) }}</td>
                <td class="text-right">
                  <button type="button" class="btn btn-sm btn-outline-secondary mr-1" data-test="teams-toggle" @click="toggleTeams(p.id)">Equipos</button>
                  <button type="button" class="btn btn-sm btn-outline-danger" data-test="delete" @click="onDelete(p.id, p.name)">Eliminar</button>
                </td>
              </tr>
              <tr v-if="openTeams === p.id"><td colspan="6" class="p-0 bg-light"><PatchTeamsPanel :patch-id="p.id" /></td></tr>
              </template>
            </tbody>
          </table>
        </div>
        <EmptyState v-else-if="!loading" icon="fa-file-import" message="Aún no hay parches importados." />
      </div>
    </div>

    <div class="card">
      <div class="card-header"><h3 class="card-title">Importar parche</h3></div>
      <div class="card-body">
        <div class="form-group">
          <label for="p-file">Archivo (máx. 5 MB)</label>
          <input id="p-file" type="file" class="form-control-file" data-test="file" @change="onFile" />
          <div v-if="fileError" class="text-danger small" data-test="err-file">{{ fileError }}</div>
        </div>
        <div class="form-row">
          <div class="form-group col-md-3">
            <label for="p-format">Formato</label>
            <select id="p-format" v-model="format" class="form-control" data-test="format" @change="onFormat">
              <option v-for="(label, key) in FORMAT_LABEL" :key="key" :value="key">{{ label }}</option>
            </select>
          </div>
          <div class="form-group col-md-4">
            <label for="p-name">Nombre</label>
            <input id="p-name" v-model="name" class="form-control" data-test="name" />
          </div>
          <div class="form-group col-md-5">
            <label for="p-hash">Hash de sixserver (opcional)</label>
            <input id="p-hash" v-model="hash" class="form-control" :class="{ 'is-invalid': hashInvalid }" maxlength="32" data-test="hash" />
            <div v-if="hashInvalid" class="invalid-feedback" data-test="err-hash">Debe tener 32 caracteres hexadecimales</div>
          </div>
        </div>
        <button type="button" class="btn btn-secondary mr-2" :disabled="!canPreview" data-test="preview" @click="doPreview">Vista previa</button>
        <button type="button" class="btn btn-success" :disabled="!canImport" data-test="import" @click="doImport">Importar</button>
      </div>

      <div v-if="preview" class="card-body border-top" data-test="preview-panel">
        <p class="mb-2">
          <strong data-test="preview-teams">{{ preview.teamCount }}</strong> equipos,
          <strong data-test="preview-players">{{ preview.playerCount }}</strong> jugadores
        </p>
        <div v-for="(w, i) in preview.warnings" :key="i" class="alert alert-warning py-2" data-test="warning">{{ w }}</div>
        <div class="table-responsive">
          <table class="table table-sm mb-0">
            <thead><tr><th>#</th><th>Nombre</th><th>Abr.</th><th>Tipo</th></tr></thead>
            <tbody>
              <tr v-for="t in preview.teams" :key="t.index" data-test="preview-team">
                <td>{{ t.index }}</td><td>{{ t.name }}</td><td>{{ t.abbr }}</td><td>{{ t.kind === 'club' ? 'Club' : 'Selección' }}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <small v-if="preview.teamCount > preview.teams.length" class="text-muted">Mostrando los primeros {{ preview.teams.length }}.</small>
      </div>
    </div>
  </div>
</template>
