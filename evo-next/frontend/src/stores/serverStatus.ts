import { ref } from 'vue'
import { defineStore } from 'pinia'
import * as api from '@/api/server'
import type { ServerStatus } from '@/api/types'

export const useServerStatusStore = defineStore('serverStatus', () => {
  const status = ref<ServerStatus | null>(null)
  const loading = ref(false)
  const error = ref(false)
  const lastFetched = ref<number | null>(null)

  // On failure the previous value stays so the UI can show stale data flagged as such.
  async function fetchStatus(): Promise<void> {
    loading.value = true
    try {
      status.value = await api.fetchServerStatus()
      lastFetched.value = Date.now()
      error.value = false
    } catch {
      error.value = true
    } finally {
      loading.value = false
    }
  }

  return { status, loading, error, lastFetched, fetchStatus }
})
