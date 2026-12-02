<script setup lang="ts">
import { computed } from 'vue'
import type { TournamentStatus } from '@/api/types'
import { STATUS_LABEL } from '@/utils/tournament'

const props = defineProps<{ status: TournamentStatus }>()

const COLORS: Record<TournamentStatus, string> = {
  draft: 'badge-secondary',
  groups: 'badge-info',
  final_league: 'badge-primary',
  knockout: 'badge-warning',
  finished: 'badge-success',
}
const cls = computed(() => COLORS[props.status])
</script>

<template>
  <span class="badge" :class="cls" data-test="status-badge">{{ STATUS_LABEL[status] }}</span>
</template>
