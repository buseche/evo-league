<script setup lang="ts">
import { computed, ref } from 'vue'
import type { TeamPick } from '@/api/profileTypes'

const props = defineProps<{ teams: TeamPick[]; modelValue: number | null; usedIndexes: number[]; label: string; invalid?: boolean; describedby?: string }>()
const emit = defineEmits<{ 'update:modelValue': [index: number | null] }>()

const filter = ref('')

// The current pick stays listed even when the filter hides it, so the select never shows blank.
const visible = computed(() => {
  const q = filter.value.trim().toLowerCase()
  if (!q) return props.teams
  return props.teams.filter((t) => t.index === props.modelValue || `${t.abbr} ${t.name}`.toLowerCase().includes(q))
})

function onChange(e: Event): void {
  const v = (e.target as HTMLSelectElement).value
  emit('update:modelValue', v === '' ? null : Number(v))
}
</script>

<template>
  <span class="d-inline-flex align-items-center" data-test="team-select">
    <input v-model="filter" class="form-control form-control-sm mr-1" style="width: 90px" placeholder="Filtrar" :aria-label="`Filtrar ${label}`" data-test="team-filter" />
    <select class="form-control form-control-sm" style="width: 200px" :value="modelValue ?? ''" :aria-label="label" :aria-invalid="invalid ? 'true' : undefined" :aria-describedby="invalid ? describedby : undefined" data-test="team" @change="onChange">
      <option value="">Sin equipo</option>
      <option v-for="t in visible" :key="t.index" :value="t.index" :disabled="t.index !== modelValue && usedIndexes.includes(t.index)">
        {{ t.abbr }} {{ t.name }}
      </option>
    </select>
  </span>
</template>
