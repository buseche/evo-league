<script setup lang="ts">
import type { TournamentTie } from '@/api/types'
import { decidedOnPenalties, legScoreLabel, nameOf } from '@/utils/tournament'

defineProps<{ tie: TournamentTie; names: Record<number, string>; teams?: Record<number, string> }>()

const sideClass = (tie: TournamentTie, entryId: number | null): string =>
  entryId !== null && tie.winnerEntryId === entryId ? 'winner font-weight-bold text-success' : ''
</script>

<template>
  <div class="card card-body p-2 mb-2" data-test="bracket-match">
    <div v-for="side in ([['homeEntryId', 'homeAggregate'], ['awayEntryId', 'awayAggregate']] as const)" :key="side[0]" class="d-flex justify-content-between" :class="sideClass(tie, tie[side[0]])">
      <span>
        {{ nameOf(names, tie[side[0]]) }}
        <small v-if="tie[side[0]] !== null && teams?.[tie[side[0]] as number]" class="text-muted" data-test="team-name">({{ teams[tie[side[0]] as number] }})</small>
      </span>
      <span data-test="tie-aggregate">{{ tie[side[1]] ?? '' }}</span>
    </div>
    <div v-if="tie.legs.length > 1" class="text-muted small mt-1" data-test="tie-legs">
      <div v-for="leg in tie.legs" :key="leg.id" data-test="tie-leg">{{ legScoreLabel(tie, leg) }}</div>
    </div>
    <small v-if="decidedOnPenalties(tie)" class="text-muted" data-test="tie-penalties">Definido en penales</small>
  </div>
</template>
