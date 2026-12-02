<script setup lang="ts">
// Without a known player id the name stays plain text: ids are never guessed.
defineProps<{ name: string; playerId?: number | undefined }>()
</script>

<template>
  <RouterLink v-if="playerId !== undefined" :to="`/players/${playerId}`" data-test="player-link">{{ name }}</RouterLink>
  <span v-else>{{ name }}</span>
</template>
