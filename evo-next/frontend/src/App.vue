<script setup lang="ts">
import { computed, onMounted, watch } from 'vue'
import { useRoute } from 'vue-router'
import AdminLayout from '@/layouts/AdminLayout.vue'
import GuestLayout from '@/layouts/GuestLayout.vue'
import { useBrandingStore } from '@/stores/branding'

const route = useRoute()
const layout = computed(() => (route.meta.layout === 'guest' ? GuestLayout : AdminLayout))

const branding = useBrandingStore()
watch(() => branding.siteName, (name) => { document.title = name }, { immediate: true })
// Public endpoint, so it also works before login.
onMounted(() => branding.load())
</script>

<template>
  <component :is="layout">
    <RouterView />
  </component>
</template>
