<script setup lang="ts">
import type { Lobby } from '@/api/types'
import { lobbyTypeBadge, lobbyTypeLabel } from '@/utils/lobbyType'

defineProps<{ lobbies: Lobby[]; busy?: boolean }>()
const emit = defineEmits<{ move: [id: number, direction: 'up' | 'down']; edit: [lobby: Lobby]; remove: [lobby: Lobby] }>()
</script>

<template>
  <div class="table-responsive">
    <table class="table table-hover mb-0">
      <thead><tr><th class="text-center">#</th><th>Nombre</th><th>Tipo</th><th class="text-center">Partidos</th><th class="text-center">Roster</th><th /></tr></thead>
      <tbody>
        <tr v-for="(l, i) in lobbies" :key="l.id" data-test="lobby-row">
          <td class="text-center" data-test="position">{{ i + 1 }}</td>
          <td>{{ l.name }}</td>
          <td><span class="badge" :class="lobbyTypeBadge(l.type)" data-test="type-badge">{{ lobbyTypeLabel(l.type) }}</span></td>
          <td class="text-center">
            <i class="fas" :class="l.showMatches ? 'fa-check text-success' : 'fa-times text-muted'" :title="l.showMatches ? 'Muestra partidos' : 'No muestra partidos'" data-test="flag-matches" />
          </td>
          <td class="text-center">
            <i class="fas" :class="l.checkRosterHash ? 'fa-check text-success' : 'fa-times text-muted'" :title="l.checkRosterHash ? 'Verifica roster' : 'No verifica roster'" data-test="flag-hash" />
          </td>
          <td class="text-right text-nowrap">
            <button type="button" class="btn btn-sm btn-outline-secondary mr-1" :disabled="busy || i === 0" title="Subir" data-test="up" @click="emit('move', l.id, 'up')"><i class="fas fa-arrow-up" /></button>
            <button type="button" class="btn btn-sm btn-outline-secondary mr-1" :disabled="busy || i === lobbies.length - 1" title="Bajar" data-test="down" @click="emit('move', l.id, 'down')"><i class="fas fa-arrow-down" /></button>
            <button type="button" class="btn btn-sm btn-outline-primary mr-1" :disabled="busy" data-test="edit" @click="emit('edit', l)">Editar</button>
            <button type="button" class="btn btn-sm btn-outline-danger" :disabled="busy" data-test="delete" @click="emit('remove', l)">Eliminar</button>
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
