<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { storeToRefs } from 'pinia'
import EmptyState from '@/components/EmptyState.vue'
import { useAuthStore } from '@/stores/auth'
import { useGuideStore } from '@/stores/guide'
import { renderMarkdown } from '@/utils/markdown'

const store = useGuideStore()
const auth = useAuthStore()
const { title, body, loaded, error } = storeToRefs(store)
const html = computed(() => renderMarkdown(body.value))

onMounted(() => store.load())
</script>

<template>
  <div>
    <div v-if="error" class="alert alert-danger" data-test="error">{{ error }}</div>
    <div v-else-if="loaded" class="card">
      <div class="card-body">
        <template v-if="html">
          <RouterLink v-if="auth.can('guide.manage')" to="/admin/guide" class="btn btn-sm btn-outline-primary float-right" data-test="edit-link">Editar guía</RouterLink>
          <h2 class="mb-3" data-test="title">{{ title }}</h2>
          <!-- eslint-disable-next-line vue/no-v-html -- sanitized by DOMPurify in renderMarkdown -->
          <div class="guide-content" data-test="content" v-html="html" />
        </template>
        <div v-else data-test="empty">
          <EmptyState icon="fa-question-circle" message="Todavía no hay una guía publicada." />
          <p v-if="auth.can('guide.manage')" class="text-center mb-0">
            <RouterLink to="/admin/guide" data-test="edit-link">Escribir la guía</RouterLink>
          </p>
        </div>
      </div>
    </div>
  </div>
</template>
