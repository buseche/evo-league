<script setup lang="ts">
import { computed } from 'vue'
import type { MatchResult } from '@/api/types'

const props = defineProps<{ result: MatchResult }>()

const CLASSES: Record<MatchResult, string> = {
  W: 'badge-success',
  D: 'badge-warning',
  L: 'badge-danger',
}
const cls = computed(() => CLASSES[props.result])
</script>

<template>
  <span class="badge" :class="cls">{{ result }}</span>
</template>
