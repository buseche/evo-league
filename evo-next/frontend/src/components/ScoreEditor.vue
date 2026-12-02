<script setup lang="ts">
import { computed, ref } from 'vue'
import type { ScorePayload, TournamentMatch } from '@/api/types'

const props = defineProps<{
  match: TournamentMatch
  names: Record<number, string>
  busy?: boolean
  // Legs in this tie and the goals each side scored in its other played legs; undefined while an earlier leg is unplayed.
  totalLegs?: number
  previous?: { home: number; away: number }
  // No other leg is pending, so this save decides the tie and a level aggregate needs penalties.
  tieSettled?: boolean
  tieWinnerId?: number | null
}>()
const emit = defineEmits<{ save: [payload: ScorePayload] }>()

const home = ref(props.match.homeScore === null ? '' : String(props.match.homeScore))
const away = ref(props.match.awayScore === null ? '' : String(props.match.awayScore))
const prior = computed(() => props.previous ?? { home: 0, away: 0 })
const storedLevel = props.match.status === 'played' && props.match.homeScore !== null && props.match.homeScore + prior.value.home === (props.match.awayScore ?? 0) + prior.value.away
// Only a stored level aggregate was decided on penalties; otherwise the winner came from the score.
const storedWinner = (): 'home' | 'away' | '' => {
  if (!storedLevel || props.tieWinnerId == null) return ''
  return props.tieWinnerId === props.match.homeEntryId ? 'home' : props.tieWinnerId === props.match.awayEntryId ? 'away' : ''
}
const penalties = ref<'home' | 'away' | ''>(storedWinner())
const error = ref<string | null>(null)

// type=number inputs bind numbers via v-model, so coerce before matching.
const isInt = (v: unknown) => /^\d+$/.test(String(v).trim())
const totalLegs = computed(() => props.totalLegs ?? 1)
const isTie = computed(() => props.match.stage === 'knockout' || props.match.stage === 'third_place')
const isLevel = computed(() => {
  if (!isInt(home.value) || !isInt(away.value)) return false
  return Number(home.value) + prior.value.home === Number(away.value) + prior.value.away
})
// Penalties apply once the tie has no pending leg, wherever the corrected leg sits.
const decidesTie = computed(() => totalLegs.value === 1 || props.tieSettled === true)
const needsPenalties = computed(() => isTie.value && decidesTie.value && isLevel.value)
const legLabel = computed(() => (isTie.value && totalLegs.value > 1 ? (props.match.leg === 1 ? 'Ida' : 'Vuelta') : null))
const homeName = computed(() => (props.match.homeEntryId === null ? 'Por definir' : (props.names[props.match.homeEntryId] ?? '-')))
const awayName = computed(() => (props.match.awayEntryId === null ? 'Por definir' : (props.names[props.match.awayEntryId] ?? '-')))
const labelPrefix = computed(() => (legLabel.value ? `${legLabel.value}: ` : ''))
const ready = computed(
  () => props.match.homeEntryId !== null && props.match.awayEntryId !== null && (props.match.leg <= 1 || props.previous !== undefined),
)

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
    <span v-if="legLabel" class="badge badge-light mr-2" data-test="leg-label">{{ legLabel }}</span>
    <span class="mr-2 text-right" style="min-width: 110px">{{ homeName }}</span>
    <input v-model="home" type="number" min="0" class="form-control form-control-sm mr-1" style="width: 64px" data-test="home-score" :aria-label="`${labelPrefix}goles de ${homeName}`" :disabled="!ready" />
    <span class="mr-1">-</span>
    <input v-model="away" type="number" min="0" class="form-control form-control-sm mr-2" style="width: 64px" data-test="away-score" :aria-label="`${labelPrefix}goles de ${awayName}`" :disabled="!ready" />
    <span class="mr-2" style="min-width: 110px">{{ awayName }}</span>
    <select v-if="needsPenalties" v-model="penalties" class="form-control form-control-sm mr-2" data-test="penalties" :aria-label="`${labelPrefix}ganador en penales entre ${homeName} y ${awayName}`">
      <option value="">Penales...</option>
      <option value="home">Gana {{ homeName }}</option>
      <option value="away">Gana {{ awayName }}</option>
    </select>
    <button type="submit" class="btn btn-sm btn-primary mr-2" data-test="save" :disabled="!ready || busy">Guardar</button>
    <span v-if="match.source" class="badge mr-2" :class="match.source === 'manual' ? 'badge-warning' : 'badge-info'" data-test="source">{{ match.source }}</span>
    <small v-if="error" class="text-danger" data-test="score-error">{{ error }}</small>
  </form>
</template>
