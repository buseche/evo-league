<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import AdminLayout from '@/layouts/AdminLayout.vue'
import GuestLayout from '@/layouts/GuestLayout.vue'

const route = useRoute()
const layout = computed(() => (route.meta.layout === 'guest' ? GuestLayout : AdminLayout))
</script>

<template>
  <component :is="layout">
    <RouterView />
  </component>
</template>
