<script setup lang="ts">
defineProps<{ label: string; value: string | number; icon: string; color: string; valueClass?: string }>()
</script>

<template>
  <div class="col-6 col-md-4 col-lg-2">
    <div class="info-box" data-test="stat">
      <span class="info-box-icon" :class="color"><i class="fas" :class="icon" /></span>
      <div class="info-box-content">
        <span class="info-box-text">{{ label }}</span>
        <span class="info-box-number" :class="valueClass">{{ value }}</span>
      </div>
    </div>
  </div>
</template>
