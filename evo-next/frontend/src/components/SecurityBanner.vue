<script setup lang="ts">
import { ref, watch } from 'vue'
import { ApiError } from '@/api/client'
import { disableDefaultAdmin, fetchSecurityStatus } from '@/api/security'
import type { SecurityStatus } from '@/api/types'
import { useNotify } from '@/composables/useNotify'
import { useAuthStore } from '@/stores/auth'

const auth = useAuthStore()
const notify = useNotify()

const status = ref<SecurityStatus | null>(null)
const pending = ref(false)
const error = ref('')

async function onDisable(): Promise<void> {
  const confirmed = await notify.confirm({
    title: 'Desactivar la cuenta Admin',
    text: 'Dejará de poder iniciar sesión. Asegúrate de que otro administrador puede entrar.',
    confirmText: 'Desactivar',
    danger: true,
  })
  if (!confirmed) return
  error.value = ''
  pending.value = true
  try {
    await disableDefaultAdmin()
    if (status.value) status.value = { ...status.value, defaultAdminActive: false }
    await notify.success('Cuenta Admin desactivada')
  } catch (e) {
    error.value = e instanceof ApiError ? e.detail : 'Error inesperado'
  } finally {
    pending.value = false
  }
}

async function load(): Promise<void> {
  try {
    status.value = await fetchSecurityStatus()
  } catch {
    // The banner is advisory; a failed lookup must not disturb the panel.
  }
}

// The layout mounts before the first navigation resolves, so the session can arrive after mount.
let requested = false
watch(
  () => auth.can('roles.manage'),
  (allowed) => {
    if (!allowed || requested) return
    requested = true
    void load()
  },
  { immediate: true },
)
</script>

<template>
  <div v-if="status">
    <div v-if="status.defaultAdminActive" class="alert alert-danger" role="alert" data-test="default-admin-alert">
      <i class="fas fa-exclamation-triangle mr-1" />
      La cuenta Admin sigue usando la contraseña por defecto (changeme). Cualquiera puede entrar como administrador.
      <div v-if="error" class="mt-2 font-weight-bold" data-test="disable-error">{{ error }}</div>
      <div class="mt-2">
        <button type="button" class="btn btn-sm btn-light" :disabled="pending" data-test="disable-admin" @click="onDisable">
          Desactivar cuenta Admin
        </button>
      </div>
    </div>
    <div v-if="status.sixserverAdminPasswordDefault" class="alert alert-warning" role="alert" data-test="sixserver-alert">
      <i class="fas fa-exclamation-circle mr-1" />
      La contraseña de administración de Sixserver es la de ejemplo. Cámbiala siguiendo la guía en
      <code>evo-next/docs/deploy-vps.md</code>.
    </div>
  </div>
</template>
