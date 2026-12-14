<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { renderMarkdown } from '@/utils/markdown'
import { GUIDE_BODY_MAX, insertAt, prefixLines, validateGuideImage, wrapSelection, type TextEdit } from '@/utils/guide'

type UploadResult = { url: string } | { error: string }

const props = defineProps<{ modelValue: string; upload: (file: File) => Promise<UploadResult>; disabled?: boolean }>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

const area = ref<HTMLTextAreaElement | null>(null)
const fileInput = ref<HTMLInputElement | null>(null)
const tab = ref<'edit' | 'preview'>('edit')
const helpOpen = ref(false)
const uploading = ref(false)
const imageError = ref<string | null>(null)
const html = computed(() => renderMarkdown(props.modelValue))

function selection(): [number, number] {
  const el = area.value
  return [el?.selectionStart ?? props.modelValue.length, el?.selectionEnd ?? props.modelValue.length]
}

async function apply(edit: TextEdit): Promise<void> {
  emit('update:modelValue', edit.value)
  await nextTick()
  const el = area.value
  if (!el) return
  el.value = edit.value
  el.focus()
  el.setSelectionRange(edit.selStart, edit.selEnd)
}

const wrap = (before: string, after: string, placeholder: string) => {
  const [s, e] = selection()
  return apply(wrapSelection(props.modelValue, s, e, before, after, placeholder))
}
const heading = () => { const [s, e] = selection(); return apply(prefixLines(props.modelValue, s, e, '## ')) }
const list = () => { const [s, e] = selection(); return apply(prefixLines(props.modelValue, s, e, '- ')) }

function link(): Promise<void> {
  const [s, e] = selection()
  const edit = wrapSelection(props.modelValue, s, e, '[', '](https://)', 'texto')
  return apply({ ...edit, selStart: edit.selEnd + 2, selEnd: edit.selEnd + 10 })
}

async function uploadFile(file: File): Promise<void> {
  imageError.value = validateGuideImage(file)
  if (imageError.value) return
  const [pos] = selection()
  uploading.value = true
  const res = await props.upload(file)
  uploading.value = false
  if ('error' in res) {
    imageError.value = res.error
    return
  }
  const alt = file.name.replace(/\.[^.]+$/, '').replace(/[[\]]/g, '') || 'imagen'
  await apply(insertAt(props.modelValue, pos, `![${alt}](${res.url})`))
}

function onPick(e: Event): void {
  const input = e.target as HTMLInputElement
  const picked = input.files?.[0]
  input.value = ''
  if (picked) void uploadFile(picked)
}

function firstImage(files: FileList | null | undefined): File | null {
  return Array.from(files ?? []).find((f) => f.type.startsWith('image/')) ?? null
}

function onPaste(e: ClipboardEvent): void {
  const img = firstImage(e.clipboardData?.files)
  if (!img) return
  e.preventDefault()
  void uploadFile(img)
}

function onDrop(e: DragEvent): void {
  const img = firstImage(e.dataTransfer?.files)
  if (!img) return
  e.preventDefault()
  void uploadFile(img)
}
</script>

<template>
  <div>
    <ul class="nav nav-tabs d-lg-none mb-2">
      <li class="nav-item">
        <button type="button" class="nav-link btn btn-link" :class="{ active: tab === 'edit' }" data-test="tab-edit" @click="tab = 'edit'">Editar</button>
      </li>
      <li class="nav-item">
        <button type="button" class="nav-link btn btn-link" :class="{ active: tab === 'preview' }" data-test="tab-preview" @click="tab = 'preview'">Vista previa</button>
      </li>
    </ul>

    <div class="row">
      <div class="col-lg-6" :class="{ 'd-none d-lg-block': tab === 'preview' }" data-test="edit-pane">
        <div class="btn-toolbar mb-2" role="toolbar" aria-label="Formato Markdown">
          <div class="btn-group btn-group-sm mr-2">
            <button type="button" class="btn btn-outline-secondary" title="Negrita" aria-label="Negrita" :disabled="disabled" data-test="tb-bold" @click="wrap('**', '**', 'negrita')"><i class="fas fa-bold" /></button>
            <button type="button" class="btn btn-outline-secondary" title="Cursiva" aria-label="Cursiva" :disabled="disabled" data-test="tb-italic" @click="wrap('*', '*', 'cursiva')"><i class="fas fa-italic" /></button>
            <button type="button" class="btn btn-outline-secondary" title="Encabezado" aria-label="Encabezado" :disabled="disabled" data-test="tb-heading" @click="heading"><i class="fas fa-heading" /></button>
            <button type="button" class="btn btn-outline-secondary" title="Lista" aria-label="Lista" :disabled="disabled" data-test="tb-list" @click="list"><i class="fas fa-list-ul" /></button>
            <button type="button" class="btn btn-outline-secondary" title="Enlace" aria-label="Enlace" :disabled="disabled" data-test="tb-link" @click="link"><i class="fas fa-link" /></button>
            <button type="button" class="btn btn-outline-secondary" title="Subir imagen" aria-label="Subir imagen" :disabled="disabled || uploading" data-test="tb-image" @click="fileInput?.click()"><i class="fas fa-image" /></button>
          </div>
          <span v-if="uploading" class="small text-muted align-self-center" data-test="uploading">Subiendo imagen...</span>
        </div>
        <input
          ref="fileInput" type="file" class="d-none" data-test="image-file"
          accept="image/png,image/jpeg,image/gif,image/webp" @change="onPick"
        />
        <div v-if="imageError" class="text-danger small mb-1" data-test="img-error">{{ imageError }}</div>
        <textarea
          ref="area" class="form-control" rows="18" data-test="body" aria-label="Contenido en Markdown"
          :value="modelValue" :disabled="disabled" :maxlength="GUIDE_BODY_MAX + 1"
          @input="emit('update:modelValue', ($event.target as HTMLTextAreaElement).value)"
          @paste="onPaste" @drop="onDrop" @dragover.prevent
        />
        <small class="form-text text-muted">{{ modelValue.length }} / {{ GUIDE_BODY_MAX }} caracteres. Puedes pegar o arrastrar imágenes (máx. 2 MB).</small>

        <button type="button" class="btn btn-link btn-sm px-0" :aria-expanded="helpOpen" data-test="help-toggle" @click="helpOpen = !helpOpen">
          Ayuda de Markdown
        </button>
        <div v-if="helpOpen" class="small bg-light border rounded p-2" data-test="help">
          <code>**negrita**</code>, <code>*cursiva*</code>, <code>## Título</code>, <code>- elemento de lista</code>,
          <code>[texto](https://enlace)</code>, <code>![descripción](url-de-imagen)</code>. Deja una línea en blanco entre párrafos.
        </div>
      </div>

      <div class="col-lg-6" :class="{ 'd-none d-lg-block': tab === 'edit' }" data-test="preview-pane">
        <!-- eslint-disable-next-line vue/no-v-html -- sanitized by DOMPurify in renderMarkdown -->
        <div class="border rounded p-3 guide-content" data-test="preview" v-html="html" />
      </div>
    </div>
  </div>
</template>
