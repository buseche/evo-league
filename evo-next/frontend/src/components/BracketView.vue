<script setup lang="ts">
import { computed } from 'vue'
import type { EmblemRef } from '@/utils/emblem'
import type { TournamentTie } from '@/api/types'
import TieCard from '@/components/TieCard.vue'
import { groupTiesByRound, roundLabel } from '@/utils/tournament'

const props = defineProps<{ ties: TournamentTie[]; names: Record<number, string>; teams?: Record<number, string>; playerIds?: Record<number, number>; emblems?: Record<number, EmblemRef> }>()
const rounds = computed(() => groupTiesByRound(props.ties))
</script>

<template>
  <div class="d-flex" style="overflow-x: auto">
    <div v-for="[round, ts] in rounds" :key="round" class="mr-4 flex-shrink-0" style="min-width: 190px" data-test="bracket-round">
      <h6 class="text-center text-muted">{{ roundLabel(round, rounds.length) }}</h6>
      <TieCard v-for="t in ts" :key="`${t.round}-${t.slot}`" :tie="t" :names="names" :teams="teams" :player-ids="playerIds" :emblems="emblems" />
    </div>
  </div>
</template>
