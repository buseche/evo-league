<script setup lang="ts">
import { ref } from 'vue'
import { useRouter } from 'vue-router'
import { ApiError } from '@/api/client'
import { useAuthStore, type RegisterPayload } from '@/stores/auth'
import { isValidSerial, normalizeSerial } from '@/utils/serial'

const auth = useAuthStore()
const router = useRouter()

const name = ref('')
const password = ref('')
const confirm = ref('')
const serial = ref('')
const email = ref('')
const pending = ref(false)
const error = ref('')
const registeredPending = ref(false)

function validate(): string {
  if (!/^[A-Za-z0-9_.-]{1,20}$/.test(name.value)) {
    return 'El usuario debe tener 1-20 caracteres (letras, números, _ . -)'
  }
  if (!password.value) return 'Ingresa una contraseña'
  if (new TextEncoder().encode(password.value).length > 72) return 'La contraseña no puede superar 72 bytes'
  if (password.value !== confirm.value) return 'Las contraseñas no coinciden'
  if (!isValidSerial(serial.value)) return 'El serial debe tener 20 caracteres alfanuméricos'
  return ''
}

async function onSubmit(): Promise<void> {
  error.value = validate()
  if (error.value) return
  const payload: RegisterPayload = {
    name: name.value,
    password: password.value,
    serial: normalizeSerial(serial.value),
  }
  if (email.value.trim()) payload.email = email.value.trim()
  pending.value = true
  try {
    await auth.register(payload)
    // A pending account has no session, so stay here and explain instead of bouncing to a guarded route.
    if (auth.user) await router.push('/')
    else registeredPending.value = true
  } catch (e) {
    error.value = e instanceof ApiError ? e.detail : 'Error inesperado'
  } finally {
    pending.value = false
  }
}
</script>

<template>
  <p class="login-box-msg">Crea tu cuenta de evo-League</p>
  <div v-if="registeredPending" class="alert alert-success" role="status">
    Cuenta creada. Queda pendiente de aprobacion por un administrador.
    <RouterLink to="/login">Ir a iniciar sesión</RouterLink>
  </div>
  <form v-else novalidate @submit.prevent="onSubmit">
    <div v-if="error" class="alert alert-danger" role="alert">{{ error }}</div>
    <div class="form-group">
      <input id="name" v-model="name" type="text" class="form-control" placeholder="Usuario" autocomplete="username" maxlength="20">
    </div>
    <div class="form-group">
      <input id="password" v-model="password" type="password" class="form-control" placeholder="Contraseña" autocomplete="new-password">
      <small class="form-text text-muted">Es la misma clave que usas en PES6 (Usuario-clave).</small>
    </div>
    <div class="form-group">
      <input id="confirm" v-model="confirm" type="password" class="form-control" placeholder="Repite la contraseña" autocomplete="new-password">
    </div>
    <div class="form-group">
      <input id="serial" v-model="serial" type="text" class="form-control" placeholder="Serial de PES6" autocomplete="off">
      <small class="form-text text-muted">
        Clave del CD de PES6 (20 caracteres, con o sin guiones). Se usa para identificarte en el servidor de juego.
      </small>
    </div>
    <div class="form-group">
      <input id="email" v-model="email" type="email" class="form-control" placeholder="Correo (opcional)" autocomplete="email">
    </div>
    <button type="submit" class="btn btn-primary btn-block" :disabled="pending">
      {{ pending ? 'Registrando...' : 'Registrarme' }}
    </button>
  </form>
  <p class="mt-3 mb-0"><RouterLink to="/login">Ya tengo cuenta</RouterLink></p>
</template>
