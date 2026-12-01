<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue'

// AdminLTE styles the auth screens through a body class.
onMounted(() => document.body.classList.add('login-page'))
onBeforeUnmount(() => document.body.classList.remove('login-page'))
</script>

<template>
  <div class="login-box">
    <div class="login-logo">
      <b>evo</b>-League
    </div>
    <div class="card">
      <div class="card-body login-card-body">
        <slot />
      </div>
    </div>
  </div>
</template>
