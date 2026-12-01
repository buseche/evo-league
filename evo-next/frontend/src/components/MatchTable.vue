<script setup lang="ts">
import type { MatchItem } from '@/api/types'
import MatchRow from './MatchRow.vue'

defineProps<{ matches: MatchItem[] }>()
</script>

<template>
  <div class="table-responsive">
    <table class="table table-hover mb-0">
      <thead>
        <tr>
          <th>Fecha</th>
          <th>Partido</th>
          <th class="text-center">Marcador</th>
          <th class="text-center">Resultado</th>
          <th class="text-right">Rating</th>
        </tr>
      </thead>
      <tbody>
        <MatchRow v-for="m in matches" :key="m.id" :match="m" />
      </tbody>
    </table>
  </div>
</template>
