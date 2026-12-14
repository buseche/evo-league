<script setup lang="ts">
// Credits are fixed on purpose: they are not configurable from the branding screen.
defineProps<{ guest?: boolean }>()
import { EMBLEM_CREDIT, EMBLEM_SOURCE_URL } from '@/utils/emblem'
const LINK_REL = 'noopener noreferrer'
// The credit is split so only the site name is a link, as the licence asks for a visible source line.
const CREDIT_LABEL = EMBLEM_CREDIT.split(': ')[0]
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
    <span class="ml-2" data-test="emblem-credit">
      &middot; {{ CREDIT_LABEL }}:
      <a :href="EMBLEM_SOURCE_URL" target="_blank" :rel="LINK_REL" data-test="link-emblems">football-logos.cc</a>
    </span>
    <template v-if="guest">
      &middot; Powered By
      <a href="https://www.bucketcode.net" target="_blank" :rel="LINK_REL" data-test="link-bucketcode">Bucketcode</a>
    </template>
  </footer>
</template>
