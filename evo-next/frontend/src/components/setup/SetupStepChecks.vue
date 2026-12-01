<script setup lang="ts">
import { computed } from 'vue'
import type { SetupCheck, SetupCheckStatus } from '@/api/types'

const props = defineProps<{ checks: SetupCheck[]; canContinue: boolean; pending: boolean; error: string }>()
defineEmits<{ back: []; recheck: []; next: [] }>()

const VIEW: Record<SetupCheckStatus, { icon: string; color: string }> = {
  ok: { icon: 'fa-check-circle', color: 'text-success' },
  warn: { icon: 'fa-exclamation-triangle', color: 'text-warning' },
  fail: { icon: 'fa-times-circle', color: 'text-danger' },
}

const count = (status: SetupCheckStatus) => props.checks.filter((c) => c.status === status).length
const summary = computed(() => `${count('ok')} correctas, ${count('warn')} avisos, ${count('fail')} fallos`)
</script>

<template>
  <div>
    <p>Comprobamos que el sistema está listo antes de crear la cuenta.</p>
    <div v-if="error" class="alert alert-danger" role="alert" data-test="error">{{ error }}</div>
    <div v-if="pending && !checks.length" class="text-center py-3"><i class="fas fa-spinner fa-spin" /> Comprobando...</div>
    <ul class="list-unstyled setup-checks">
      <li v-for="c in checks" :key="c.key" class="setup-check" :data-status="c.status" data-test="check">
        <i class="fas fa-lg setup-check-icon" :class="[VIEW[c.status].icon, VIEW[c.status].color]" />
        <div>
          <strong>{{ c.label }}</strong>
          <div class="small text-muted">{{ c.detail }}</div>
        </div>
      </li>
    </ul>
    <p v-if="checks.length" class="small mb-3" data-test="summary">{{ summary }}</p>
    <div v-if="checks.length && !canContinue" class="alert alert-warning small" data-test="blocked">
      Hay fallos que impiden continuar. Corrígelos y pulsa "Volver a comprobar".
    </div>
    <div class="setup-actions">
      <button type="button" class="btn btn-outline-secondary" data-test="back" @click="$emit('back')">Atrás</button>
      <button type="button" class="btn btn-outline-primary" :disabled="pending" data-test="recheck" @click="$emit('recheck')">
        <i class="fas fa-sync-alt" :class="{ 'fa-spin': pending }" /> Volver a comprobar
      </button>
      <button type="button" class="btn btn-primary" :disabled="!canContinue || pending" data-test="step2-next" @click="$emit('next')">Continuar</button>
    </div>
  </div>
</template>
