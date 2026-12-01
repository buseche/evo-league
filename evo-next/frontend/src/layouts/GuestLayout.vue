<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue'
import { useRoute } from 'vue-router'
import AppBrand from '@/components/AppBrand.vue'
import AppFooter from '@/components/AppFooter.vue'

const route = useRoute()

// AdminLTE styles the auth screens through a body class.
onMounted(() => document.body.classList.add('login-page'))
onBeforeUnmount(() => document.body.classList.remove('login-page'))
</script>

<template>
  <div class="login-box" :class="{ 'setup-box': route.meta.isSetup }">
    <div class="login-logo">
      <AppBrand :max-height="60" />
    </div>
    <div class="card">
      <div class="card-body login-card-body">
        <slot />
      </div>
    </div>
    <AppFooter guest />
  </div>
</template>
