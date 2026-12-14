<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { emblemUrl } from '@/utils/emblem'

// The file is Emblem.vue per the project naming; the explicit name satisfies the multi-word lint rule.
defineOptions({ name: 'EmblemImage' })

// Either the stored emblem (patchId + teamIndex + version) or an explicit `src` for previews.
const props = withDefaults(
  defineProps<{ patchId?: number | null; teamIndex?: number | null; version?: string | null; src?: string; name: string; size?: number }>(),
  { patchId: null, teamIndex: null, version: null, src: undefined, size: 20 },
)

const failed = ref(false)
const url = computed(() => {
  if (props.src) return props.src
  if (props.patchId === null || props.teamIndex === null || !props.version) return null
  return emblemUrl({ patchId: props.patchId, teamIndex: props.teamIndex, version: props.version })
})
watch(url, () => {
  failed.value = false
})
const box = computed(() => ({ width: `${props.size}px`, height: `${props.size}px` }))
</script>

<template>
  <img
    v-if="url && !failed"
    :src="url"
    :alt="`Escudo de ${name}`"
    :width="size"
    :height="size"
    loading="lazy"
    referrerpolicy="no-referrer"
    class="emblem align-middle"
    style="object-fit: contain"
    data-test="emblem-img"
    @error="failed = true"
  />
  <span v-else class="emblem d-inline-block align-middle text-center text-muted" :style="box" aria-hidden="true" data-test="emblem-fallback">
    <i class="fas fa-shield-alt" :style="{ fontSize: `${Math.round(size * 0.7)}px`, lineHeight: `${size}px`, opacity: 0.35 }" />
  </span>
</template>
