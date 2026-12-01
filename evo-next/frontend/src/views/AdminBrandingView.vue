<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { storeToRefs } from 'pinia'
import AppBrand from '@/components/AppBrand.vue'
import { useNotify } from '@/composables/useNotify'
import { useBrandingStore } from '@/stores/branding'
import { SITE_NAME_MAX, validateLogo, validateSiteName } from '@/utils/branding'

const store = useBrandingStore()
const notify = useNotify()
const { siteName, hasLogo, loading, error } = storeToRefs(store)

const file = ref<File | null>(null)
const fileError = ref<string | null>(null)
const fileInput = ref<HTMLInputElement | null>(null)
const nameDraft = ref(siteName.value)
const nameError = computed(() => validateSiteName(nameDraft.value))
const nameChanged = computed(() => nameDraft.value.trim() !== siteName.value)

// The store can finish loading after mount; keep the field in sync unless the admin is editing.
watch(siteName, (v) => { nameDraft.value = v })

function onFile(e: Event): void {
  const picked = (e.target as HTMLInputElement).files?.[0] ?? null
  file.value = null
  fileError.value = null
  if (!picked) return
  fileError.value = validateLogo(picked)
  if (!fileError.value) file.value = picked
}

async function doUpload(): Promise<void> {
  if (!file.value) return
  if (await store.uploadLogo(file.value)) {
    file.value = null
    if (fileInput.value) fileInput.value.value = ''
    void notify.success('Logo subido')
  }
}

async function doRemove(): Promise<void> {
  const ok = await notify.confirm({
    title: 'Quitar logo',
    text: 'Se volverá a mostrar el nombre del sitio.',
    confirmText: 'Quitar',
    danger: true,
  })
  if (ok && (await store.removeLogo())) void notify.success('Logo eliminado')
}

async function doSaveName(): Promise<void> {
  if (nameError.value) return
  if (await store.saveSiteName(nameDraft.value.trim())) void notify.success('Nombre del sitio guardado')
}
</script>

<template>
  <div>
    <div v-if="error" class="alert alert-danger" data-test="error">{{ error }}</div>

    <div class="card">
      <div class="card-header"><h3 class="card-title">Logo</h3></div>
      <div class="card-body">
        <div class="mb-3 p-3 bg-dark rounded d-inline-block" data-test="preview"><AppBrand :max-height="60" /></div>
        <div class="form-group">
          <label for="b-file">Imagen (PNG, JPG, GIF o WebP, máx. 1 MB)</label>
          <input
            id="b-file" ref="fileInput" type="file" class="form-control-file" data-test="file"
            accept="image/png,image/jpeg,image/gif,image/webp" @change="onFile"
          />
          <div v-if="fileError" class="text-danger small" data-test="err-file">{{ fileError }}</div>
          <small class="form-text text-muted">No se admite SVG por seguridad.</small>
        </div>
        <button type="button" class="btn btn-success mr-2" :disabled="!file || loading" data-test="upload" @click="doUpload">Subir logo</button>
        <button type="button" class="btn btn-outline-danger" :disabled="!hasLogo || loading" data-test="remove" @click="doRemove">Quitar logo</button>
      </div>
    </div>

    <div class="card">
      <div class="card-header"><h3 class="card-title">Nombre del sitio</h3></div>
      <div class="card-body">
        <div class="form-group">
          <label for="b-name">Nombre (1-{{ SITE_NAME_MAX }} caracteres)</label>
          <input id="b-name" v-model="nameDraft" class="form-control" :class="{ 'is-invalid': nameError }" data-test="name" />
          <div v-if="nameError" class="invalid-feedback" data-test="err-name">{{ nameError }}</div>
        </div>
        <button type="button" class="btn btn-primary" :disabled="!!nameError || !nameChanged || loading" data-test="save-name" @click="doSaveName">Guardar</button>
      </div>
    </div>
  </div>
</template>
