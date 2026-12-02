<script setup lang="ts">
import type { ScorePayload, TournamentMatch, TournamentTie } from '@/api/types'
import ScoreEditor from '@/components/ScoreEditor.vue'
import { groupTiesByRound, priorGoals, roundLabel, tieSettled } from '@/utils/tournament'

defineProps<{
  ties: TournamentTie[]
  thirdPlace: TournamentTie | null
  names: Record<number, string>
  editable: boolean
  busy: boolean
}>()
const emit = defineEmits<{ save: [match: TournamentMatch, payload: ScorePayload] }>()

const totalRounds = (ties: TournamentTie[]): number => Math.max(0, ...ties.map((t) => t.round))
const nameOrDash = (names: Record<number, string>, id: number | null) => names[id ?? -1] ?? '-'
</script>

<template>
  <div>
    <template v-for="[round, ts] in groupTiesByRound(ties)" :key="round">
      <h6 class="text-muted" data-test="round-title">{{ roundLabel(round, totalRounds(ties)) }}</h6>
      <template v-for="t in ts" :key="t.slot">
        <template v-for="m in t.legs" :key="m.id">
          <ScoreEditor
            v-if="editable"
            :key="`${m.id}-${m.homeScore}-${m.awayScore}-${t.winnerEntryId}`"
            :match="m"
            :names="names"
            :busy="busy"
            :total-legs="t.legs.length"
            :previous="priorGoals(t.legs, m)"
            :tie-settled="tieSettled(t.legs, m)"
            :tie-winner-id="t.winnerEntryId"
            @save="emit('save', m, $event)"
          />
          <p v-else class="mb-1">{{ nameOrDash(names, m.homeEntryId) }} {{ m.homeScore }} - {{ m.awayScore }} {{ nameOrDash(names, m.awayEntryId) }}</p>
        </template>
      </template>
    </template>

    <div v-if="thirdPlace" class="mt-3" data-test="third-place-editors">
      <h6 class="text-muted">Tercer puesto</h6>
      <template v-for="m in thirdPlace.legs" :key="m.id">
        <ScoreEditor v-if="editable" :key="`${m.id}-${m.homeScore}-${m.awayScore}-${thirdPlace.winnerEntryId}`" :match="m" :names="names" :busy="busy" :tie-winner-id="thirdPlace.winnerEntryId" @save="emit('save', m, $event)" />
        <p v-else class="mb-1">{{ nameOrDash(names, m.homeEntryId) }} {{ m.homeScore }} - {{ m.awayScore }} {{ nameOrDash(names, m.awayEntryId) }}</p>
      </template>
    </div>
  </div>
</template>
