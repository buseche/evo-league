<script setup lang="ts">
import { nextTick, onMounted, ref } from 'vue'

defineProps<{ title: string }>()
const emit = defineEmits<{ close: [] }>()

const root = ref<HTMLElement | null>(null)

// Focus lands on the first field so the keyboard flow starts inside the dialog.
onMounted(async () => {
  await nextTick()
  const field = root.value?.querySelector<HTMLElement>('input, select, textarea')
  ;(field ?? root.value?.querySelector<HTMLElement>('button'))?.focus()
})
</script>

<template>
  <div>
    <div ref="root" class="modal fade show d-block" role="dialog" aria-modal="true" tabindex="-1" data-test="modal" @keydown.esc="emit('close')">
      <div class="modal-dialog">
        <div class="modal-content">
          <div class="modal-header">
            <h5 class="modal-title">{{ title }}</h5>
            <button type="button" class="close" aria-label="Cerrar" data-test="modal-close" @click="emit('close')"><span aria-hidden="true">&times;</span></button>
          </div>
          <slot />
        </div>
      </div>
    </div>
    <div class="modal-backdrop fade show" />
  </div>
</template>
