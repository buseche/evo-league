<script setup lang="ts">
import { computed } from 'vue'
import type { Trophies } from '@/api/profileTypes'

const props = defineProps<{ trophies: Trophies }>()

const isEmpty = computed(() => !props.trophies.seasonMedals.length && !props.trophies.tournamentTitles.length && !props.trophies.awards.length)
const place = (position: number) => `${position}.º puesto`
</script>

<template>
  <div class="card" data-test="trophies">
    <div class="card-header"><h3 class="card-title">Trofeos</h3></div>
    <div class="card-body">
      <p v-if="isEmpty" class="text-muted mb-0" data-test="trophies-empty">Aún no tienes trofeos.</p>
      <template v-else>
        <h6 v-if="trophies.seasonMedals.length">Temporadas</h6>
        <ul class="list-unstyled">
          <li v-for="m in trophies.seasonMedals" :key="`${m.season}-${m.position}`" data-test="medal">
            <i class="fas fa-medal text-warning mr-1" />Temporada {{ m.season }}: {{ place(m.position) }}
          </li>
        </ul>
        <h6 v-if="trophies.tournamentTitles.length">Torneos</h6>
        <ul class="list-unstyled">
          <li v-for="t in trophies.tournamentTitles" :key="t.tournamentId" data-test="title">
            <i class="fas fa-trophy text-warning mr-1" /><RouterLink :to="`/tournaments/${t.tournamentId}`">{{ t.name }}</RouterLink>: {{ place(t.position) }}
          </li>
        </ul>
        <h6 v-if="trophies.awards.length">Premios</h6>
        <ul class="list-unstyled mb-0">
          <li v-for="(a, i) in trophies.awards" :key="`${a.type}-${a.title}-${i}`" data-test="award"><i class="fas fa-award text-warning mr-1" />{{ a.title }}</li>
        </ul>
      </template>
    </div>
  </div>
</template>
