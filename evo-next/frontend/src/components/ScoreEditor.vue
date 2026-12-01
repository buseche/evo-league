<script setup lang="ts">
import { computed, ref } from 'vue'
import type { ScorePayload, TournamentMatch } from '@/api/types'

const props = defineProps<{ match: TournamentMatch; names: Record<number, string>; busy?: boolean }>()
const emit = defineEmits<{ save: [payload: ScorePayload] }>()

const home = ref(props.match.homeScore === null ? '' : String(props.match.homeScore))
const away = ref(props.match.awayScore === null ? '' : String(props.match.awayScore))
const penalties = ref<'home' | 'away' | ''>('')
const error = ref<string | null>(null)

// type=number inputs bind numbers via v-model, so coerce before matching.
const isInt = (v: unknown) => /^\d+$/.test(String(v).trim())
const isDraw = computed(() => isInt(home.value) && isInt(away.value) && Number(home.value) === Number(away.value))
const needsPenalties = computed(() => props.match.stage === 'knockout' && isDraw.value)
const ready = computed(() => props.match.homeEntryId !== null && props.match.awayEntryId !== null)

function submit(): void {
  if (!isInt(home.value) || !isInt(away.value)) {
    error.value = 'Los goles deben ser enteros no negativos'
    return
  }
  if (needsPenalties.value && !penalties.value) {
    error.value = 'Indica quién gana en penales'
    return
  }
  error.value = null
  const payload: ScorePayload = { homeScore: Number(home.value), awayScore: Number(away.value) }
  if (needsPenalties.value && penalties.value) payload.penaltiesWinner = penalties.value
  emit('save', payload)
}
</script>

<template>
  <form class="form-inline mb-2" data-test="score-editor" @submit.prevent="submit">
    <span class="mr-2 text-right" style="min-width: 110px">{{ match.homeEntryId === null ? 'Por definir' : names[match.homeEntryId] }}</span>
    <input v-model="home" type="number" min="0" class="form-control form-control-sm mr-1" style="width: 64px" data-test="home-score" :disabled="!ready" />
    <span class="mr-1">-</span>
    <input v-model="away" type="number" min="0" class="form-control form-control-sm mr-2" style="width: 64px" data-test="away-score" :disabled="!ready" />
    <span class="mr-2" style="min-width: 110px">{{ match.awayEntryId === null ? 'Por definir' : names[match.awayEntryId] }}</span>
    <select v-if="needsPenalties" v-model="penalties" class="form-control form-control-sm mr-2" data-test="penalties">
      <option value="">Penales...</option>
      <option value="home">Gana local</option>
      <option value="away">Gana visitante</option>
    </select>
    <button type="submit" class="btn btn-sm btn-primary mr-2" data-test="save" :disabled="!ready || busy">Guardar</button>
    <span v-if="match.source" class="badge mr-2" :class="match.source === 'manual' ? 'badge-warning' : 'badge-info'" data-test="source">{{ match.source }}</span>
    <small v-if="error" class="text-danger" data-test="score-error">{{ error }}</small>
  </form>
</template>
