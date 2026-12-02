<script setup lang="ts">
import type { StandingRow } from '@/api/types'
import { nameOf } from '@/utils/tournament'
import PlayerLink from './PlayerLink.vue'

defineProps<{ rows: StandingRow[]; names: Record<number, string>; qualifiers: number; teams?: Record<number, string>; playerIds?: Record<number, number> }>()
</script>

<template>
  <div class="table-responsive">
    <table class="table table-sm mb-0">
      <thead>
        <tr>
          <th>#</th><th>Jugador</th><th class="text-right">PJ</th><th class="text-right">G</th>
          <th class="text-right">E</th><th class="text-right">P</th><th class="text-right">GF</th>
          <th class="text-right">GC</th><th class="text-right">DG</th><th class="text-right">Pts</th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="r in rows"
          :key="r.entryId"
          data-test="standing-row"
          :class="{ 'table-success': r.position <= qualifiers, qualified: r.position <= qualifiers }"
        >
          <td>{{ r.position }}</td>
          <td>
            <PlayerLink :name="nameOf(names, r.entryId)" :player-id="playerIds?.[r.entryId]" />
            <small v-if="teams?.[r.entryId]" class="text-muted" data-test="team-name">({{ teams[r.entryId] }})</small>
          </td>
          <td class="text-right">{{ r.played }}</td>
          <td class="text-right">{{ r.won }}</td>
          <td class="text-right">{{ r.drawn }}</td>
          <td class="text-right">{{ r.lost }}</td>
          <td class="text-right">{{ r.gf }}</td>
          <td class="text-right">{{ r.ga }}</td>
          <td class="text-right">{{ r.gd }}</td>
          <td class="text-right font-weight-bold">{{ r.points }}</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
