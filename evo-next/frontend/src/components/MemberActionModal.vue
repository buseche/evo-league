<script setup lang="ts">
import { computed, ref } from 'vue'
import AppModal from '@/components/AppModal.vue'
import type { Member, SanctionInput } from '@/api/adminTypes'

export type ActionMode = 'reject' | 'ban' | 'warn'
export type ActionPayload = { reason: string } & Partial<Omit<SanctionInput, 'reason'>>

const props = defineProps<{ mode: ActionMode; member: Member; busy: boolean; error: string | null }>()
const emit = defineEmits<{ submit: [payload: ActionPayload]; close: [] }>()

const QUICK_REASONS = ['Serial duplicado', 'Nombre inapropiado', 'Datos incompletos', 'Registro de prueba']
const DAY_OPTIONS = [1, 3, 7, 15, 30, 90]
const CUSTOM = 'custom'

const TITLES: Record<ActionMode, string> = { reject: 'Rechazar a', ban: 'Banear a', warn: 'Advertir a' }
const SUBMIT: Record<ActionMode, string> = { reject: 'Rechazar', ban: 'Banear', warn: 'Advertir' }

const reason = ref('')
const quick = ref('')
const duration = ref('permanent')
const customDays = ref('')
const forumLink = ref('')
const touched = ref(false)

const maxReason = computed(() => (props.mode === 'reject' ? 50 : 100))
const isSanction = computed(() => props.mode !== 'reject')

function onQuick(): void {
  if (quick.value) reason.value = quick.value
}

const days = computed<number | undefined | null>(() => {
  if (duration.value === 'permanent') return undefined
  if (duration.value !== CUSTOM) return Number(duration.value)
  const n = Number(customDays.value)
  return Number.isInteger(n) && n >= 1 ? n : null
})

const errors = computed(() => {
  const list: string[] = []
  const r = reason.value.trim()
  if (!r) list.push('El motivo es obligatorio')
  if (r.length > maxReason.value) list.push(`El motivo admite como máximo ${maxReason.value} caracteres`)
  if (isSanction.value && days.value === null) list.push('Indica un número entero de días (1 o más)')
  if (forumLink.value.length > 200) list.push('El enlace admite como máximo 200 caracteres')
  return list
})

function onSubmit(): void {
  touched.value = true
  if (errors.value.length) return
  const payload: ActionPayload = { reason: reason.value.trim() }
  if (isSanction.value) {
    if (days.value != null) payload.days = days.value
    const link = forumLink.value.trim()
    if (link) payload.forumLink = link
  }
  emit('submit', payload)
}
</script>

<template>
  <AppModal :title="`${TITLES[mode]} ${member.name}`" @close="emit('close')">
    <form novalidate data-test="action-form" @submit.prevent="onSubmit">
      <div class="modal-body">
        <div v-if="mode === 'reject'" class="form-group">
          <label for="quick-reason">Motivo rápido</label>
          <select id="quick-reason" v-model="quick" class="form-control" data-test="quick-reason" @change="onQuick">
            <option value="">Otro (escribir abajo)</option>
            <option v-for="q in QUICK_REASONS" :key="q" :value="q">{{ q }}</option>
          </select>
        </div>
        <div class="form-group">
          <label for="action-reason">Motivo</label>
          <input id="action-reason" v-model="reason" class="form-control" :maxlength="maxReason + 20" data-test="reason" />
          <small class="text-muted">{{ reason.trim().length }}/{{ maxReason }}</small>
        </div>
        <template v-if="isSanction">
          <div class="form-group">
            <label for="action-duration">Duración</label>
            <select id="action-duration" v-model="duration" class="form-control" data-test="duration">
              <option value="permanent">Permanente</option>
              <option v-for="d in DAY_OPTIONS" :key="d" :value="String(d)">{{ d }} {{ d === 1 ? 'día' : 'días' }}</option>
              <option :value="CUSTOM">Personalizada...</option>
            </select>
            <input v-if="duration === CUSTOM" v-model="customDays" type="number" min="1" class="form-control mt-2" placeholder="Días" aria-label="Días personalizados" data-test="custom-days" />
          </div>
          <div class="form-group">
            <label for="action-forum">Enlace del foro (opcional)</label>
            <input id="action-forum" v-model="forumLink" class="form-control" data-test="forum-link" />
          </div>
        </template>
        <ul v-if="touched && errors.length" class="text-danger pl-3 mb-2" data-test="validation">
          <li v-for="e in errors" :key="e">{{ e }}</li>
        </ul>
        <div v-if="error" class="alert alert-danger mb-0" data-test="modal-error">{{ error }}</div>
      </div>
      <div class="modal-footer">
        <button type="button" class="btn btn-default" data-test="cancel" @click="emit('close')">Cancelar</button>
        <button type="submit" class="btn btn-danger" :disabled="busy" data-test="submit">{{ SUBMIT[mode] }}</button>
      </div>
    </form>
  </AppModal>
</template>
