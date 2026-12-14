<script setup lang="ts">
import { computed } from 'vue'
import type { TournamentMatch } from '@/api/types'
import { groupByRound, nameOf } from '@/utils/tournament'
import type { EmblemRef } from '@/utils/emblem'
import Emblem from './Emblem.vue'
import PlayerLink from './PlayerLink.vue'

const props = defineProps<{ matches: TournamentMatch[]; names: Record<number, string>; teams?: Record<number, string>; playerIds?: Record<number, number>; emblems?: Record<number, EmblemRef> }>()
const rounds = computed(() => groupByRound(props.matches))
const idOf = (entryId: number | null) => (entryId === null ? undefined : props.playerIds?.[entryId])
</script>

<template>
  <div>
    <div v-for="[round, ms] in rounds" :key="round" class="mb-2" data-test="fixture-round">
      <h6 class="text-muted mb-1">Jornada {{ round }}</h6>
      <ul class="list-unstyled mb-0">
        <li v-for="m in ms" :key="m.id" class="d-flex justify-content-between border-bottom py-1" data-test="fixture">
          <span class="text-right flex-fill"><Emblem v-if="m.homeEntryId !== null && emblems?.[m.homeEntryId]" :patch-id="emblems[m.homeEntryId]!.patchId" :team-index="emblems[m.homeEntryId]!.teamIndex" :version="emblems[m.homeEntryId]!.version" :name="teams?.[m.homeEntryId] ?? ''" :size="18" class="mr-1" /><PlayerLink :name="nameOf(names, m.homeEntryId)" :player-id="idOf(m.homeEntryId)" />
            <small v-if="m.homeEntryId !== null && teams?.[m.homeEntryId]" class="text-muted" data-test="team-name">({{ teams[m.homeEntryId] }})</small>
          </span>
          <strong class="px-3" data-test="fixture-score">
            {{ m.status === 'played' ? `${m.homeScore} - ${m.awayScore}` : 'vs' }}
          </strong>
          <span class="flex-fill"><Emblem v-if="m.awayEntryId !== null && emblems?.[m.awayEntryId]" :patch-id="emblems[m.awayEntryId]!.patchId" :team-index="emblems[m.awayEntryId]!.teamIndex" :version="emblems[m.awayEntryId]!.version" :name="teams?.[m.awayEntryId] ?? ''" :size="18" class="mr-1" /><PlayerLink :name="nameOf(names, m.awayEntryId)" :player-id="idOf(m.awayEntryId)" />
            <small v-if="m.awayEntryId !== null && teams?.[m.awayEntryId]" class="text-muted" data-test="team-name">({{ teams[m.awayEntryId] }})</small>
          </span>
        </li>
      </ul>
    </div>
  </div>
</template>
