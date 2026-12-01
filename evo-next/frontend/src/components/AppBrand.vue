<script setup lang="ts">
import { ref, watch } from 'vue'
import { storeToRefs } from 'pinia'
import { useBrandingStore } from '@/stores/branding'

withDefaults(defineProps<{ maxHeight?: number }>(), { maxHeight: 33 })
const { siteName, logoUrl } = storeToRefs(useBrandingStore())

// Un logo roto (404 o archivo corrupto) cae al texto; una nueva version lo reintenta.
const failed = ref(false)
watch(logoUrl, () => (failed.value = false))
</script>

<template>
  <span v-if="logoUrl && !failed" class="brand-logo-wrap" data-test="brand-logo-wrap">
    <img
      :src="logoUrl"
      :alt="siteName"
      :style="{ maxHeight: `${maxHeight}px`, maxWidth: '100%' }"
      class="brand-logo"
      data-test="brand-logo"
      @error="failed = true"
    />
  </span>
  <span v-else class="brand-text font-weight-light" data-test="brand-text">{{ siteName }}</span>
</template>

<style scoped>
/* En flujo (sin float de AdminLTE) para que .brand-link conserve su altura y no pise el menu. */
.brand-logo-wrap {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  min-width: 0;
  /* Altura estable del brand-link para cualquier logo (igual al maxHeight por defecto). */
  min-height: 33px;
}

.brand-logo {
  display: block;
  width: auto;
  height: auto;
  object-fit: contain;
}
</style>
