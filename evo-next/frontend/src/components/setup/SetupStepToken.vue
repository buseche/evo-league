<script setup lang="ts">
import { useNotify } from '@/composables/useNotify'

const token = defineModel<string>({ required: true })
defineProps<{ pending: boolean; error: string }>()
defineEmits<{ next: [] }>()

const COMMAND = 'docker compose logs evo-next | grep -i "setup"'
const notify = useNotify()

// Pasted tokens often carry spaces or line breaks; the server compares them uppercase.
function onInput(event: Event): void {
  token.value = (event.target as HTMLInputElement).value.replace(/\s+/g, '').toUpperCase()
}

async function copy(): Promise<void> {
  try {
    await navigator.clipboard.writeText(COMMAND)
    await notify.success('Comando copiado')
  } catch {
    await notify.error('No se pudo copiar, selecciona el texto a mano')
  }
}
</script>

<template>
  <form novalidate @submit.prevent="token && $emit('next')">
    <p>
      Esta es una instalación nueva. Para demostrar que controlas el servidor, el sistema ha escrito un
      <strong>token de un solo uso</strong> en su registro (log). Ejecútalo en la máquina del servidor:
    </p>
    <div class="setup-code" data-test="command">
      <code>{{ COMMAND }}</code>
      <button type="button" class="btn btn-sm btn-outline-secondary" data-test="copy" @click="copy">
        <i class="far fa-copy" /> Copiar
      </button>
    </div>
    <p class="text-muted small">El token se cambia en cada reinicio del servidor.</p>
    <div v-if="error" class="alert alert-danger" role="alert" data-test="error">{{ error }}</div>
    <div class="form-group">
      <label for="setup-token">Token de configuración</label>
      <input
        id="setup-token"
        :value="token"
        type="text"
        class="form-control text-monospace"
        placeholder="Pega aquí el token"
        autocomplete="off"
        spellcheck="false"
        autocapitalize="characters"
        @input="onInput"
      >
    </div>
    <button type="submit" class="btn btn-primary btn-block" :disabled="!token || pending" data-test="step1-next">
      {{ pending ? 'Verificando...' : 'Continuar' }}
    </button>
  </form>
</template>
