<script setup lang="ts">
import { computed } from 'vue'
import type { Podium } from '@/api/types'
import PlayerLink from '@/components/PlayerLink.vue'
import { nameOf } from '@/utils/tournament'

const props = defineProps<{ podium: Podium; names: Record<number, string>; playerIds?: Record<number, number> }>()

const places = computed(() =>
  [
    { key: 'first', medal: 'fa-trophy text-warning', entry: props.podium.first, label: 'Campeón' },
    { key: 'second', medal: 'fa-medal text-secondary', entry: props.podium.second, label: 'Subcampeón' },
    { key: 'third', medal: 'fa-medal text-orange', entry: props.podium.third, label: 'Tercer puesto' },
  ].filter((p) => p.entry !== null),
)
</script>

<template>
  <ul class="list-unstyled mb-0" data-test="podium-list">
    <li v-for="p in places" :key="p.key" class="py-1" :data-test="`podium-${p.key}`">
      <i class="fas mr-2" :class="p.medal" />{{ p.label }}: <strong><PlayerLink :name="nameOf(names, p.entry)" :player-id="p.entry === null ? undefined : playerIds?.[p.entry]" /></strong>
    </li>
  </ul>
</template>
