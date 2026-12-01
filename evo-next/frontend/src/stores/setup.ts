import { ref } from 'vue'
import { defineStore } from 'pinia'
import { ApiError } from '@/api/client'
import { completeSetup, fetchSetupChecks, fetchSetupStatus, verifySetupToken } from '@/api/setup'
import type { SetupCheck, SetupCompletePayload } from '@/api/types'

export const normalizeSetupToken = (raw: string): string => raw.trim().toUpperCase()

export const useSetupStore = defineStore('setup', () => {
  const required = ref<boolean | null>(null)
  const loaded = ref(false)
  // Kept only in memory on purpose: it proves control of the server and must not outlive the tab state.
  const token = ref('')
  const checks = ref<SetupCheck[]>([])
  const canContinue = ref(false)
  const loading = ref(false)
  const error = ref('')
  const errorStatus = ref(0)

  function fail(e: unknown): void {
    error.value = e instanceof ApiError ? e.detail : 'Error inesperado'
    errorStatus.value = e instanceof ApiError ? e.status : 0
  }

  async function run(action: () => Promise<void>): Promise<boolean> {
    error.value = ''
    errorStatus.value = 0
    loading.value = true
    try {
      await action()
      return true
    } catch (e) {
      fail(e)
      return false
    } finally {
      loading.value = false
    }
  }

  async function loadStatus(): Promise<void> {
    try {
      required.value = (await fetchSetupStatus()).required
    } catch {
      // A backend hiccup must never lock people out of the normal login.
      required.value = false
    } finally {
      loaded.value = true
    }
  }

  const verifyToken = (raw: string): Promise<boolean> =>
    run(async () => {
      const candidate = normalizeSetupToken(raw)
      await verifySetupToken(candidate)
      token.value = candidate
    })

  async function loadChecks(): Promise<boolean> {
    const ok = await run(async () => {
      const result = await fetchSetupChecks(token.value)
      checks.value = result.checks
      canContinue.value = result.canContinue
    })
    if (!ok) canContinue.value = false
    return ok
  }

  const complete = (payload: Omit<SetupCompletePayload, 'token'>): Promise<boolean> =>
    run(async () => {
      await completeSetup({ ...payload, token: token.value })
      token.value = ''
      required.value = false
    })

  return { required, loaded, token, checks, canContinue, loading, error, errorStatus, loadStatus, verifyToken, loadChecks, complete }
})
