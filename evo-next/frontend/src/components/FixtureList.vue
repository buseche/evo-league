<script setup lang="ts">
import { computed } from 'vue'
import type { TournamentMatch } from '@/api/types'
import { groupByRound, nameOf } from '@/utils/tournament'

const props = defineProps<{ matches: TournamentMatch[]; names: Record<number, string>; teams?: Record<number, string> }>()
const rounds = computed(() => groupByRound(props.matches))
</script>

<template>
  <div>
    <div v-for="[round, ms] in rounds" :key="round" class="mb-2" data-test="fixture-round">
      <h6 class="text-muted mb-1">Jornada {{ round }}</h6>
      <ul class="list-unstyled mb-0">
        <li v-for="m in ms" :key="m.id" class="d-flex justify-content-between border-bottom py-1" data-test="fixture">
          <span class="text-right flex-fill">{{ nameOf(names, m.homeEntryId) }}
            <small v-if="m.homeEntryId !== null && teams?.[m.homeEntryId]" class="text-muted" data-test="team-name">({{ teams[m.homeEntryId] }})</small>
          </span>
          <strong class="px-3" data-test="fixture-score">
            {{ m.status === 'played' ? `${m.homeScore} - ${m.awayScore}` : 'vs' }}
          </strong>
          <span class="flex-fill">{{ nameOf(names, m.awayEntryId) }}
            <small v-if="m.awayEntryId !== null && teams?.[m.awayEntryId]" class="text-muted" data-test="team-name">({{ teams[m.awayEntryId] }})</small>
          </span>
        </li>
      </ul>
    </div>
  </div>
</template>
