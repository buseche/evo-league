<script setup lang="ts">
defineProps<{ current: number; labels: string[] }>()
</script>

<template>
  <ol class="setup-steps" aria-label="Pasos de la configuración">
    <li
      v-for="(label, i) in labels"
      :key="label"
      class="setup-step"
      :class="{ active: i + 1 === current, done: i + 1 < current }"
      :aria-current="i + 1 === current ? 'step' : undefined"
      data-test="step"
    >
      <span class="setup-step-dot"><i v-if="i + 1 < current" class="fas fa-check" /><template v-else>{{ i + 1 }}</template></span>
      <span class="setup-step-label">{{ label }}</span>
    </li>
  </ol>
</template>
