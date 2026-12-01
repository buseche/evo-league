<script setup lang="ts">
// Credits are fixed on purpose: they are not configurable from the branding screen.
defineProps<{ guest?: boolean }>()
const LINK_REL = 'noopener noreferrer'
</script>

<template>
  <footer :class="guest ? 'text-center text-muted small mt-3' : 'main-footer'" data-test="app-footer">
    <div v-if="!guest" class="float-right d-none d-sm-inline">
      Powered By
      <a href="https://www.bucketcode.net" target="_blank" :rel="LINK_REL" data-test="link-bucketcode">Bucketcode</a>
    </div>
    <span>
      evo-League creado por
      <a href="https://github.com/IkeC/evo-league" target="_blank" :rel="LINK_REL" data-test="link-ikec">IkeC</a>
    </span>
    <template v-if="guest">
      &middot; Powered By
      <a href="https://www.bucketcode.net" target="_blank" :rel="LINK_REL" data-test="link-bucketcode">Bucketcode</a>
    </template>
  </footer>
</template>
