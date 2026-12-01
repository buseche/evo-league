<script setup lang="ts">
import { computed, ref } from 'vue'

const name = defineModel<string>('name', { required: true })
const password = defineModel<string>('password', { required: true })
const confirm = defineModel<string>('confirm', { required: true })
const serial = defineModel<string>('serial', { required: true })
const props = defineProps<{ pending: boolean; error: string }>()
defineEmits<{ back: []; submit: [] }>()

const NAME_RE = /^[A-Za-z0-9_.-]{1,20}$/
const MAX_PASSWORD_BYTES = 72
const show = ref(false)

const problems = computed(() => {
  const list: string[] = []
  if (name.value && !NAME_RE.test(name.value)) list.push('El usuario debe tener 1-20 caracteres (letras, números, _ . -)')
  if (new TextEncoder().encode(password.value).length > MAX_PASSWORD_BYTES) list.push('La contraseña no puede superar 72 bytes')
  if (confirm.value && password.value !== confirm.value) list.push('Las contraseñas no coinciden')
  return list
})
const canSubmit = computed(
  () => NAME_RE.test(name.value) && password.value !== '' && password.value === confirm.value && problems.value.length === 0 && !props.pending,
)
</script>

<template>
  <form novalidate @submit.prevent="canSubmit && $emit('submit')">
    <div class="alert alert-info small" data-test="admin-info">
      <i class="fas fa-info-circle" /> Si la cuenta de fábrica <strong>Admin</strong> sigue con la contraseña por defecto, se desactivará.
    </div>
    <div v-if="error" class="alert alert-danger" role="alert" data-test="error">{{ error }}</div>
    <div v-if="problems.length" class="alert alert-warning small" data-test="problems">
      <div v-for="p in problems" :key="p">{{ p }}</div>
    </div>
    <div class="form-group">
      <label for="setup-name">Nombre de usuario</label>
      <input id="setup-name" v-model="name" type="text" class="form-control" maxlength="20" autocomplete="username">
    </div>
    <div class="form-group">
      <label for="setup-password">Contraseña</label>
      <div class="input-group">
        <input id="setup-password" v-model="password" :type="show ? 'text' : 'password'" class="form-control" autocomplete="new-password">
        <div class="input-group-append">
          <button type="button" class="btn btn-outline-secondary" :aria-label="show ? 'Ocultar contraseña' : 'Mostrar contraseña'" data-test="toggle-password" @click="show = !show">
            <i class="fas" :class="show ? 'fa-eye-slash' : 'fa-eye'" />
          </button>
        </div>
      </div>
      <small class="form-text text-muted">Es la misma clave que usas en PES6 si juegas con esta cuenta.</small>
    </div>
    <div class="form-group">
      <label for="setup-confirm">Repite la contraseña</label>
      <input id="setup-confirm" v-model="confirm" :type="show ? 'text' : 'password'" class="form-control" autocomplete="new-password">
    </div>
    <div class="form-group">
      <label for="setup-serial">Serial de PES6 (opcional)</label>
      <input id="setup-serial" v-model="serial" type="text" class="form-control" autocomplete="off">
      <small class="form-text text-muted">Solo si este administrador también jugará en el servidor.</small>
    </div>
    <div class="setup-actions">
      <button type="button" class="btn btn-outline-secondary" data-test="back" @click="$emit('back')">Atrás</button>
      <button type="submit" class="btn btn-primary" :disabled="!canSubmit" data-test="submit">
        {{ pending ? 'Creando...' : 'Crear superadministrador' }}
      </button>
    </div>
  </form>
</template>
