import { ref } from 'vue'
import { defineStore } from 'pinia'
import { ApiError } from '@/api/client'
import * as api from '@/api/lobbies'
import type { LobbiesState, Lobby, LobbyInput, RunningLobby } from '@/api/types'
import { runningMatches } from '@/utils/lobbyDiff'

export const POLL_INTERVAL_MS = 3_000
export const POLL_MAX_ATTEMPTS = 30

export type RestartOutcome = 'success' | 'timeout'

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms))
const messageOf = (e: unknown) => (e instanceof ApiError ? e.detail : 'Error inesperado')

export const useLobbiesStore = defineStore('lobbies', () => {
  const lobbies = ref<Lobby[]>([])
  const running = ref<RunningLobby[]>([])
  const pending = ref(false)
  const restartConfigured = ref(false)
  const runningStartedAt = ref<string | null>(null)
  const loading = ref(false)
  const saving = ref(false)
  const error = ref<string | null>(null)
  const restarting = ref(false)
  const restartOutcome = ref<RestartOutcome | null>(null)
  // Bumped to invalidate an in-flight wait (view unmounted or a new restart started).
  let pollToken = 0

  function applyState(s: LobbiesState): void {
    lobbies.value = Array.isArray(s.lobbies) ? s.lobbies : []
    running.value = Array.isArray(s.running) ? s.running : []
    pending.value = !!s.pending
    restartConfigured.value = !!s.restartConfigured
    runningStartedAt.value = s.runningStartedAt ?? null
  }

  // Returns false on failure so callers keep form state; the message lands in `error`.
  async function run(flag: typeof loading, task: () => Promise<void>): Promise<boolean> {
    flag.value = true
    error.value = null
    try {
      await task()
      return true
    } catch (e) {
      error.value = messageOf(e)
      return false
    } finally {
      flag.value = false
    }
  }

  const load = () => run(loading, async () => applyState(await api.fetchLobbies()))

  const create = (input: LobbyInput) =>
    run(saving, async () => {
      const saved = await api.createLobby(input)
      lobbies.value = [...lobbies.value, saved]
      pending.value = true
    })

  const update = (id: number, input: LobbyInput) =>
    run(saving, async () => {
      const saved = await api.updateLobby(id, input)
      lobbies.value = lobbies.value.map((l) => (l.id === id ? saved : l))
      pending.value = true
    })

  const remove = (id: number) =>
    run(saving, async () => {
      await api.deleteLobby(id)
      lobbies.value = lobbies.value.filter((l) => l.id !== id).map((l, i) => ({ ...l, position: i + 1 }))
      pending.value = true
    })

  async function reorder(id: number, direction: 'up' | 'down'): Promise<boolean> {
    const from = lobbies.value.findIndex((l) => l.id === id)
    const to = direction === 'up' ? from - 1 : from + 1
    if (from < 0 || to < 0 || to >= lobbies.value.length) return true
    const previous = lobbies.value
    const next = [...previous]
    const [moved] = next.splice(from, 1)
    next.splice(to, 0, moved!)
    lobbies.value = next.map((l, i) => ({ ...l, position: i + 1 }))
    const ok = await run(saving, async () => {
      const res = await api.reorderLobbies(next.map((l) => l.id))
      lobbies.value = res.lobbies
      pending.value = true
    })
    if (!ok) lobbies.value = previous
    return ok
  }

  const importRunning = () =>
    run(saving, async () => {
      const res = await api.importRunningLobbies()
      lobbies.value = res.lobbies
    })

  // Load failures are expected while the game server is down, so they never reach `error`.
  async function waitForRestart(): Promise<boolean> {
    const token = ++pollToken
    restarting.value = true
    for (let i = 0; i < POLL_MAX_ATTEMPTS; i++) {
      await sleep(POLL_INTERVAL_MS)
      if (token !== pollToken) return false
      try {
        const s = await api.fetchLobbies()
        if (token !== pollToken) return false
        applyState(s)
        if (runningMatches(s.lobbies, s.running)) {
          restartOutcome.value = 'success'
          restarting.value = false
          return true
        }
      } catch {
        // Server still coming back up; keep waiting.
      }
    }
    if (token === pollToken) {
      restartOutcome.value = 'timeout'
      restarting.value = false
    }
    return false
  }

  async function restart(confirm: boolean): Promise<boolean> {
    if (!confirm) return false
    restartOutcome.value = null
    const accepted = await run(saving, async () => {
      await api.restartServer()
    })
    if (!accepted) return false
    return waitForRestart()
  }

  function stopPolling(): void {
    pollToken++
    restarting.value = false
  }

  const clearError = () => {
    error.value = null
  }

  return {
    lobbies, running, pending, restartConfigured, runningStartedAt, loading, saving, error, restarting, restartOutcome,
    load, create, update, remove, reorder, importRunning, restart, stopPolling, clearError,
  }
})
