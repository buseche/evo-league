<script setup lang="ts">
import { ref } from 'vue'
import { useRouter } from 'vue-router'
import { ApiError } from '@/api/client'
import SetupStepAdmin from '@/components/setup/SetupStepAdmin.vue'
import SetupStepChecks from '@/components/setup/SetupStepChecks.vue'
import SetupStepDone from '@/components/setup/SetupStepDone.vue'
import SetupStepToken from '@/components/setup/SetupStepToken.vue'
import SetupSteps from '@/components/setup/SetupSteps.vue'
import { useNotify } from '@/composables/useNotify'
import { useAuthStore } from '@/stores/auth'
import { useSetupStore } from '@/stores/setup'
import { normalizeSerial } from '@/utils/serial'

const LABELS = ['Verificación', 'Comprobaciones', 'Superadmin', 'Listo']

const setup = useSetupStore()
const auth = useAuthStore()
const router = useRouter()
const notify = useNotify()

const step = ref(1)
const token = ref('')
const name = ref('')
const password = ref('')
const confirm = ref('')
const serial = ref('')
const enterPending = ref(false)
const enterError = ref('')

async function onVerify(): Promise<void> {
  if (!(await setup.verifyToken(token.value))) return
  step.value = 2
  await setup.loadChecks()
}

function clearPasswords(): void {
  password.value = ''
  confirm.value = ''
}

function backFromAdmin(): void {
  clearPasswords()
  step.value = 2
}

function friendlyCreateError(): string {
  if (setup.errorStatus === 409) {
    return `Ese nombre ya está en uso o el sistema dejó de cumplir las comprobaciones. ${setup.error}`
  }
  return setup.error
}

async function onCreate(): Promise<void> {
  const serialValue = normalizeSerial(serial.value)
  const ok = await setup.complete({
    name: name.value,
    password: password.value,
    ...(serialValue ? { serial: serialValue } : {}),
  })
  clearPasswords()
  if (!ok) return
  step.value = 4
  await notify.success('Superadministrador creado')
}

async function onEnter(): Promise<void> {
  enterError.value = ''
  enterPending.value = true
  try {
    // The session cookie came with the create response; /me only hydrates the store.
    await auth.fetchMe()
    await router.replace('/')
  } catch (e) {
    enterError.value = e instanceof ApiError ? e.detail : 'Error inesperado'
  } finally {
    enterPending.value = false
  }
}
</script>

<template>
  <div>
    <h4 class="text-center mb-3">Configuración inicial</h4>
    <SetupSteps :current="step" :labels="LABELS" />
    <SetupStepToken v-if="step === 1" v-model="token" :pending="setup.loading" :error="setup.error" @next="onVerify" />
    <SetupStepChecks
      v-else-if="step === 2"
      :checks="setup.checks"
      :can-continue="setup.canContinue"
      :pending="setup.loading"
      :error="setup.error"
      @back="step = 1"
      @recheck="setup.loadChecks()"
      @next="step = 3"
    />
    <SetupStepAdmin
      v-else-if="step === 3"
      v-model:name="name"
      v-model:password="password"
      v-model:confirm="confirm"
      v-model:serial="serial"
      :pending="setup.loading"
      :error="friendlyCreateError()"
      @back="backFromAdmin"
      @submit="onCreate"
    />
    <SetupStepDone v-else :pending="enterPending" :error="enterError" @enter="onEnter" />
  </div>
</template>
