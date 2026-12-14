import { ref } from 'vue'
import { defineStore } from 'pinia'
import { ApiError } from '@/api/client'
import * as api from '@/api/guide'
import type { Guide } from '@/api/types'

const errorMessage = (e: unknown) => (e instanceof ApiError ? e.detail : 'Error inesperado')

export const useGuideStore = defineStore('guide', () => {
  const title = ref('')
  const body = ref('')
  const updatedAt = ref<string | null>(null)
  const loaded = ref(false)
  const loading = ref(false)
  const error = ref<string | null>(null)

  function apply(g: Guide): void {
    title.value = g.title
    body.value = g.body
    updatedAt.value = g.updatedAt
  }

  // Returns false on failure; the message lands in `error` so views keep their draft.
  async function run(task: () => Promise<void>): Promise<boolean> {
    loading.value = true
    error.value = null
    try {
      await task()
      return true
    } catch (e) {
      error.value = errorMessage(e)
      return false
    } finally {
      loading.value = false
    }
  }

  const load = async () => {
    const ok = await run(async () => apply(await api.fetchGuide()))
    loaded.value = true
    return ok
  }

  const save = (t: string, b: string) => run(async () => apply(await api.updateGuide(t, b)))

  // Separate from `loading`/`error`: an upload must not disable saving nor hide the form.
  async function uploadImage(file: Blob): Promise<{ url: string } | { error: string }> {
    try {
      const res = await api.uploadGuideImage(file)
      return { url: res.url }
    } catch (e) {
      return { error: errorMessage(e) }
    }
  }

  return { title, body, updatedAt, loaded, loading, error, load, save, uploadImage }
})
