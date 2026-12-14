<script setup lang="ts">
import type { StandingRow } from '@/api/types'
import { nameOf } from '@/utils/tournament'
import type { EmblemRef } from '@/utils/emblem'
import Emblem from './Emblem.vue'
import PlayerLink from './PlayerLink.vue'

defineProps<{ rows: StandingRow[]; names: Record<number, string>; qualifiers: number; teams?: Record<number, string>; playerIds?: Record<number, number>; emblems?: Record<number, EmblemRef> }>()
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
            <Emblem v-if="emblems?.[r.entryId]" :patch-id="emblems[r.entryId]!.patchId" :team-index="emblems[r.entryId]!.teamIndex" :version="emblems[r.entryId]!.version" :name="teams?.[r.entryId] ?? ''" :size="18" class="mr-1" />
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
