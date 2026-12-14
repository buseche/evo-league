<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import { storeToRefs } from 'pinia'
import MarkdownEditor from '@/components/MarkdownEditor.vue'
import { useNotify } from '@/composables/useNotify'
import { useGuideStore } from '@/stores/guide'
import { GUIDE_TITLE_MAX, validateGuideBody, validateGuideTitle } from '@/utils/guide'

const store = useGuideStore()
const notify = useNotify()
const { title, body, loading, error } = storeToRefs(store)

const titleDraft = ref(title.value)
const bodyDraft = ref(body.value)
const titleError = computed(() => validateGuideTitle(titleDraft.value))
const bodyError = computed(() => validateGuideBody(bodyDraft.value))
const dirty = computed(() => titleDraft.value.trim() !== title.value || bodyDraft.value !== body.value)
const canSave = computed(() => dirty.value && !titleError.value && !bodyError.value && !loading.value)

function syncDrafts(): void {
  titleDraft.value = title.value
  bodyDraft.value = body.value
}

// Drafts follow the store only while pristine, so a late load never clobbers typing.
watch([title, body], () => { if (!dirty.value || !store.loaded) syncDrafts() })
onMounted(async () => {
  if (!store.loaded) await store.load()
  syncDrafts()
})

async function doSave(): Promise<void> {
  if (!canSave.value) return
  if (await store.save(titleDraft.value.trim(), bodyDraft.value)) {
    syncDrafts()
    void notify.success('Guía guardada')
  }
}

const upload = (file: File) => store.uploadImage(file)

function warnUnload(e: BeforeUnloadEvent): void {
  if (dirty.value) e.preventDefault()
}
window.addEventListener('beforeunload', warnUnload)
onBeforeUnmount(() => window.removeEventListener('beforeunload', warnUnload))

onBeforeRouteLeave(async () => {
  if (!dirty.value) return true
  return notify.confirm({
    title: 'Cambios sin guardar',
    text: 'Si sales ahora perderás los cambios de la guía.',
    confirmText: 'Salir sin guardar',
    danger: true,
  })
})
</script>

<template>
  <div>
    <div v-if="error" class="alert alert-danger" data-test="error">{{ error }}</div>

    <div class="card">
      <div class="card-body">
        <div class="form-group">
          <label for="g-title">Título (1-{{ GUIDE_TITLE_MAX }} caracteres)</label>
          <input id="g-title" v-model="titleDraft" class="form-control" :class="{ 'is-invalid': titleError }" data-test="title" />
          <div v-if="titleError" class="invalid-feedback" data-test="err-title">{{ titleError }}</div>
        </div>

        <MarkdownEditor v-model="bodyDraft" :upload="upload" />
        <div v-if="bodyError" class="text-danger small mt-1" data-test="err-body">{{ bodyError }}</div>
      </div>
      <div class="card-footer d-flex align-items-center">
        <button type="button" class="btn btn-primary mr-3" :disabled="!canSave" data-test="save" @click="doSave">Guardar</button>
        <span v-if="dirty" class="text-warning small" data-test="dirty">Cambios sin guardar</span>
      </div>
    </div>
  </div>
</template>
