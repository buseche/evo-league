<script setup lang="ts">
import { ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ApiError } from '@/api/client'
import { useAuthStore } from '@/stores/auth'

const auth = useAuthStore()
const route = useRoute()
const router = useRouter()

const name = ref('')
const password = ref('')
const pending = ref(false)
const error = ref('')

// Only same-site relative targets are honoured to avoid open redirects.
function redirectTarget(): string {
  const r = route.query.redirect
  return typeof r === 'string' && r.startsWith('/') && !r.startsWith('//') ? r : '/'
}

async function onSubmit(): Promise<void> {
  error.value = ''
  pending.value = true
  try {
    await auth.login(name.value.trim(), password.value)
    await router.push(redirectTarget())
  } catch (e) {
    error.value = e instanceof ApiError ? e.detail : 'Error inesperado'
  } finally {
    pending.value = false
  }
}
</script>

<template>
  <p class="login-box-msg">Inicia sesión con tu cuenta de PES6</p>
  <form novalidate @submit.prevent="onSubmit">
    <div v-if="error" class="alert alert-danger" role="alert">{{ error }}</div>
    <div class="input-group mb-3">
      <input id="name" v-model="name" type="text" class="form-control" placeholder="Usuario" autocomplete="username" required>
      <div class="input-group-append"><div class="input-group-text"><span class="fas fa-user" /></div></div>
    </div>
    <div class="input-group mb-3">
      <input id="password" v-model="password" type="password" class="form-control" placeholder="Contraseña" autocomplete="current-password" required>
      <div class="input-group-append"><div class="input-group-text"><span class="fas fa-lock" /></div></div>
    </div>
    <button type="submit" class="btn btn-primary btn-block" :disabled="pending">
      {{ pending ? 'Entrando...' : 'Entrar' }}
    </button>
  </form>
  <p class="mt-3 mb-0"><RouterLink to="/register">Crear una cuenta</RouterLink></p>
</template>
