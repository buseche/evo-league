<script setup lang="ts">
import { computed, reactive, ref } from 'vue'
import type { Lobby, LobbyInput } from '@/api/types'
import { DIVISIONS, parseLobbyType, serializeLobbyType, type LobbyKind } from '@/utils/lobbyType'

const props = defineProps<{ lobby?: Lobby | null; saving?: boolean; error?: string | null }>()
const emit = defineEmits<{ save: [input: LobbyInput]; cancel: [] }>()

const NAME_MAX = 48
const initial = parseLobbyType(props.lobby?.type ?? 'open')
const form = reactive({
  name: props.lobby?.name ?? '',
  kind: (props.lobby?.type === 'noStats' ? 'noStats' : initial.kind) as LobbyKind,
  divisions: [...initial.divisions] as string[],
  showMatches: props.lobby?.showMatches ?? true,
  checkRosterHash: props.lobby?.checkRosterHash ?? false,
})
const submitted = ref(false)

const trimmedName = computed(() => form.name.trim())
const nameError = computed(() => (trimmedName.value.length < 1 || trimmedName.value.length > NAME_MAX ? `El nombre debe tener entre 1 y ${NAME_MAX} caracteres` : null))
const typeError = computed(() => (form.kind === 'restricted' && form.divisions.length === 0 ? 'Selecciona al menos una división' : null))

function submit(): void {
  submitted.value = true
  if (nameError.value || typeError.value) return
  emit('save', {
    name: trimmedName.value,
    type: serializeLobbyType(form.kind, form.divisions),
    showMatches: form.showMatches,
    checkRosterHash: form.checkRosterHash,
  })
}
</script>

<template>
  <form novalidate data-test="lobby-form" @submit.prevent="submit">
    <div class="form-row">
      <div class="form-group col-md-6">
        <label for="l-name">Nombre</label>
        <input id="l-name" v-model="form.name" class="form-control" :class="{ 'is-invalid': submitted && nameError }" :maxlength="NAME_MAX + 20" data-test="name" />
        <div v-if="submitted && nameError" class="invalid-feedback" data-test="err-name">{{ nameError }}</div>
      </div>
      <div class="form-group col-md-6">
        <label for="l-type">Tipo</label>
        <select id="l-type" v-model="form.kind" class="form-control" data-test="type">
          <option value="open">Abierto</option>
          <option value="noStats">Sin estadísticas (los partidos no cuentan)</option>
          <option value="restricted">Restringido (solo ciertas divisiones)</option>
        </select>
      </div>
    </div>

    <div v-if="form.kind === 'restricted'" class="form-group" data-test="divisions">
      <div v-for="d in DIVISIONS" :key="d" class="custom-control custom-checkbox custom-control-inline">
        <input :id="`l-div-${d}`" v-model="form.divisions" type="checkbox" class="custom-control-input" :value="d" :data-test="`div-${d}`" />
        <label class="custom-control-label" :for="`l-div-${d}`">{{ d }}</label>
      </div>
      <div v-if="submitted && typeError" class="text-danger small" data-test="err-type">{{ typeError }}</div>
    </div>

    <div class="form-group">
      <div class="custom-control custom-switch">
        <input id="l-show" v-model="form.showMatches" type="checkbox" class="custom-control-input" data-test="show-matches" />
        <label class="custom-control-label" for="l-show">Mostrar partidos</label>
      </div>
      <div class="custom-control custom-switch">
        <input id="l-hash" v-model="form.checkRosterHash" type="checkbox" class="custom-control-input" data-test="check-hash" />
        <label class="custom-control-label" for="l-hash">Verificar que todos tengan el mismo roster/parche</label>
      </div>
    </div>

    <div v-if="error" class="alert alert-danger py-2" data-test="err-form">{{ error }}</div>
    <button type="submit" class="btn btn-success mr-2" :disabled="saving" data-test="save">Guardar</button>
    <button type="button" class="btn btn-default" data-test="cancel" @click="emit('cancel')">Cancelar</button>
  </form>
</template>
