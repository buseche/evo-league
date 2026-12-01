<script setup lang="ts">
import type { MatchItem } from '@/api/types'
import { formatDate, formatSigned, signedClass } from '@/utils/format'
import ResultBadge from './ResultBadge.vue'

defineProps<{ match: MatchItem }>()

// Fall back to player names when the match has no team data.
const side = (team: string | null, players: string[]) => team ?? (players.join(', ') || '-')
</script>

<template>
  <tr data-test="match-row">
    <td class="text-nowrap">{{ formatDate(match.playedAt) }}</td>
    <td>
      <strong :class="{ 'text-primary': match.isHome }">{{ side(match.homeTeam, match.homePlayers) }}</strong>
      <span class="text-muted"> vs </span>
      <strong :class="{ 'text-primary': !match.isHome }">{{ side(match.awayTeam, match.awayPlayers) }}</strong>
      <div class="small text-muted">
        {{ match.homePlayers.join(', ') }} - {{ match.awayPlayers.join(', ') }}
      </div>
    </td>
    <td class="text-center text-nowrap">{{ match.homeScore }} - {{ match.awayScore }}</td>
    <td class="text-center"><ResultBadge :result="match.result" /></td>
    <td class="text-right text-nowrap" :class="signedClass(match.ratingDiff)">{{ formatSigned(match.ratingDiff) }}</td>
  </tr>
</template>
