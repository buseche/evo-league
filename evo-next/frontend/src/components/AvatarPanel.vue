<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { storeToRefs } from 'pinia'
import { useNotify } from '@/composables/useNotify'
import { useProfileStore } from '@/stores/profile'
import { validateAvatar } from '@/utils/profileForm'

const store = useProfileStore()
const notify = useNotify()
const { me, avatarBusy, avatarError } = storeToRefs(store)

const file = ref<File | null>(null)
const fileError = ref<string | null>(null)
const previewUrl = ref<string | null>(null)
const input = ref<HTMLInputElement | null>(null)

const shownError = computed(() => fileError.value ?? avatarError.value)

function clearPick(): void {
  if (previewUrl.value) URL.revokeObjectURL(previewUrl.value)
  previewUrl.value = null
  file.value = null
  if (input.value) input.value.value = ''
}

function onFile(e: Event): void {
  const picked = (e.target as HTMLInputElement).files?.[0] ?? null
  clearPick()
  fileError.value = null
  avatarError.value = null
  if (!picked) return
  fileError.value = validateAvatar(picked)
  if (fileError.value) return
  file.value = picked
  previewUrl.value = URL.createObjectURL(picked)
}

async function upload(): Promise<void> {
  if (!file.value) return
  if (await store.uploadAvatar(file.value)) {
    clearPick()
    void notify.success('Avatar actualizado')
  }
}

async function remove(): Promise<void> {
  const ok = await notify.confirm({ title: 'Eliminar avatar', text: 'Se quitará tu imagen de perfil.', confirmText: 'Eliminar', danger: true })
  if (ok && (await store.removeAvatar())) void notify.success('Avatar eliminado')
}

onBeforeUnmount(clearPick)
</script>

<template>
  <div class="card">
    <div class="card-header"><h3 class="card-title">Avatar</h3></div>
    <div class="card-body">
      <img v-if="previewUrl" :src="previewUrl" alt="Vista previa del avatar" class="img-thumbnail mb-2" style="max-width: 160px" data-test="avatar-preview" />
      <img v-else-if="me?.avatarUrl" :src="me.avatarUrl" alt="Avatar" class="img-thumbnail mb-2" style="max-width: 160px" data-test="avatar-img" />
      <p v-else class="text-muted" data-test="avatar-empty">Sin avatar.</p>
      <div class="form-group">
        <label for="avatar-file">Imagen (PNG, JPG o GIF, máx. 512 KB)</label>
        <input id="avatar-file" ref="input" type="file" accept="image/png,image/jpeg,image/gif" class="form-control-file" data-test="avatar-file" @change="onFile" />
        <div v-if="shownError" class="text-danger small" role="alert" data-test="avatar-error">{{ shownError }}</div>
      </div>
      <button type="button" class="btn btn-success mr-2" :disabled="!file || avatarBusy" data-test="avatar-upload" @click="upload">
        {{ me?.avatarUrl ? 'Reemplazar avatar' : 'Subir avatar' }}
      </button>
      <button type="button" class="btn btn-outline-danger" :disabled="!me?.avatarUrl || avatarBusy" data-test="avatar-delete" @click="remove">Eliminar avatar</button>
    </div>
  </div>
</template>
