<script setup lang="ts">
import type { MatchItem } from '@/api/types'
import { formatDate, formatSigned, signedClass } from '@/utils/format'
import { settingsEntries } from '@/utils/matchSettings'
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
      <details v-if="match.settings" class="small mt-1" data-test="match-settings">
        <summary class="text-muted">Configuración del partido</summary>
        <dl class="row mb-0 mt-1">
          <template v-for="e in settingsEntries(match.settings)" :key="e.label">
            <dt class="col-6 col-md-3 font-weight-normal text-muted">{{ e.label }}</dt>
            <dd class="col-6 col-md-3 mb-1">{{ e.value }}</dd>
          </template>
        </dl>
      </details>
    </td>
    <td class="text-center text-nowrap">{{ match.homeScore }} - {{ match.awayScore }}</td>
    <td class="text-center"><ResultBadge :result="match.result" /></td>
    <td class="text-right text-nowrap" :class="signedClass(match.ratingDiff)">{{ formatSigned(match.ratingDiff) }}</td>
  </tr>
</template>
