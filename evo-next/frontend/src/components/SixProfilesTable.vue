<script setup lang="ts">
import type { SixProfile } from '@/api/profileTypes'
import EmptyState from './EmptyState.vue'

defineProps<{ profiles: SixProfile[] }>()

const pct = (n: number) => `${n.toFixed(2)}%`
</script>

<template>
  <EmptyState v-if="!profiles.length" icon="fa-gamepad" message="Sin perfiles de Sixserver." />
  <div v-else class="table-responsive">
    <table class="table table-sm mb-0">
      <thead>
        <tr>
          <th>Perfil</th><th class="text-right">Puntos</th><th class="text-right">Rating</th>
          <th class="text-right">Temporada (G/E/P)</th><th class="text-right">% Victorias</th><th class="text-right">% DC</th>
          <th class="text-right">Total (G/E/P)</th><th class="text-right">% Victorias</th><th class="text-right">% DC</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="p in profiles" :key="p.name" data-test="six-row">
          <td>{{ p.name }}</td>
          <td class="text-right">{{ p.points }}</td>
          <td class="text-right">{{ p.rating }}</td>
          <td class="text-right">{{ p.season.won }}/{{ p.season.drawn }}/{{ p.season.lost }}</td>
          <td class="text-right">{{ pct(p.season.winPercent) }}</td>
          <td class="text-right">{{ pct(p.season.dcPercent) }}</td>
          <td class="text-right">{{ p.total.won }}/{{ p.total.drawn }}/{{ p.total.lost }}</td>
          <td class="text-right">{{ pct(p.total.winPercent) }}</td>
          <td class="text-right">{{ pct(p.total.dcPercent) }}</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
