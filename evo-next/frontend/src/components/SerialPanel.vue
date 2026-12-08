<script setup lang="ts">
import { ref } from 'vue'
import { storeToRefs } from 'pinia'
import { useNotify } from '@/composables/useNotify'
import { useProfileStore } from '@/stores/profile'

const store = useProfileStore()
const notify = useNotify()
const { me, serialBusy, serialError } = storeToRefs(store)

const serial = ref('')
const password = ref('')
const localError = ref<string | null>(null)

async function submit(): Promise<void> {
  localError.value = null
  if (!serial.value.trim() || !password.value) {
    localError.value = 'Indica el serial y tu contraseña actual.'
    return
  }
  const ok = await store.changeSerial({ serial: serial.value, password: password.value })
  // The password is never kept after a request; the serial stays so a typo can be fixed.
  password.value = ''
  if (ok) {
    serial.value = ''
    void notify.success('Serial actualizado')
  }
}
</script>

<template>
  <div class="card">
    <div class="card-header"><h3 class="card-title">Serial del juego</h3></div>
    <form class="card-body" novalidate data-test="serial-form" @submit.prevent="submit">
      <p class="mb-2" data-test="serial-status">
        Estado: <strong>{{ me?.serial ? `Registrado: ${me.serial}` : 'No registrado' }}</strong>
      </p>
      <div class="form-group">
        <label for="s-serial">Serial de PES6</label>
        <input id="s-serial" v-model="serial" class="form-control" autocomplete="off" placeholder="XXXX-XXXX-XXXX-XXXX-XXXX" data-test="serial-input" />
      </div>
      <div class="form-group">
        <label for="s-password">Contraseña actual</label>
        <input id="s-password" v-model="password" type="password" class="form-control" autocomplete="current-password" data-test="serial-password" />
        <small class="form-text text-muted">Necesaria para recalcular el acceso al juego.</small>
      </div>
      <div v-if="localError || serialError" role="alert" class="alert alert-danger" data-test="serial-error">{{ localError ?? serialError }}</div>
      <button type="submit" class="btn btn-primary" :disabled="serialBusy" data-test="serial-save">{{ me?.serial ? 'Reemplazar serial' : 'Registrar serial' }}</button>
    </form>
  </div>
</template>
