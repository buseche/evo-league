<script setup lang="ts">
import { computed } from 'vue'
import type { TournamentMatch } from '@/api/types'
import { groupByRound, nameOf, roundLabel } from '@/utils/tournament'
import PlayerLink from './PlayerLink.vue'

const props = defineProps<{ matches: TournamentMatch[]; names: Record<number, string>; teams?: Record<number, string>; playerIds?: Record<number, number> }>()
const rounds = computed(() => groupByRound(props.matches))
const idOf = (entryId: number | null) => (entryId === null ? undefined : props.playerIds?.[entryId])

function sideClass(m: TournamentMatch, entryId: number | null): string {
  return entryId !== null && m.winnerEntryId === entryId ? 'winner font-weight-bold text-success' : ''
}
</script>

<template>
  <div class="d-flex" style="overflow-x: auto">
    <div v-for="[round, ms] in rounds" :key="round" class="mr-4 flex-shrink-0" style="min-width: 190px" data-test="bracket-round">
      <h6 class="text-center text-muted">{{ roundLabel(round, rounds.length) }}</h6>
      <div v-for="m in ms" :key="m.id" class="card card-body p-2 mb-2" data-test="bracket-match">
        <div class="d-flex justify-content-between" :class="sideClass(m, m.homeEntryId)">
          <span>
            <PlayerLink :name="nameOf(names, m.homeEntryId)" :player-id="idOf(m.homeEntryId)" />
            <small v-if="m.homeEntryId !== null && teams?.[m.homeEntryId]" class="text-muted" data-test="team-name">({{ teams[m.homeEntryId] }})</small>
          </span><span>{{ m.homeScore ?? '' }}</span>
        </div>
        <div class="d-flex justify-content-between" :class="sideClass(m, m.awayEntryId)">
          <span>
            <PlayerLink :name="nameOf(names, m.awayEntryId)" :player-id="idOf(m.awayEntryId)" />
            <small v-if="m.awayEntryId !== null && teams?.[m.awayEntryId]" class="text-muted" data-test="team-name">({{ teams[m.awayEntryId] }})</small>
          </span><span>{{ m.awayScore ?? '' }}</span>
        </div>
      </div>
    </div>
  </div>
</template>
