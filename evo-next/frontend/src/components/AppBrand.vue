<script setup lang="ts">
import { storeToRefs } from 'pinia'
import { useBrandingStore } from '@/stores/branding'

withDefaults(defineProps<{ maxHeight?: number }>(), { maxHeight: 33 })
const { siteName, logoUrl } = storeToRefs(useBrandingStore())
</script>

<template>
  <img v-if="logoUrl" :src="logoUrl" :alt="siteName" :style="{ maxHeight: `${maxHeight}px` }" class="brand-image" data-test="brand-logo" />
  <span v-else class="brand-text font-weight-light" data-test="brand-text">{{ siteName }}</span>
</template>
