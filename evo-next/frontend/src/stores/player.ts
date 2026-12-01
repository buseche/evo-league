import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { ApiError } from '@/api/client'
import * as api from '@/api/player'
import type { MatchItem, PlayerProfile, PlayerSummary } from '@/api/types'

const DEFAULT_LIMIT = 20

export const usePlayerStore = defineStore('player', () => {
  const profiles = ref<PlayerProfile[]>([])
  const summary = ref<PlayerSummary | null>(null)
  const matches = ref<MatchItem[]>([])
  const nextCursor = ref<number | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)
  // Page size is remembered so loadMore keeps the size loadFirst used.
  const pageSize = ref(DEFAULT_LIMIT)

  const hasMore = computed(() => nextCursor.value !== null)

  async function run(task: () => Promise<void>): Promise<void> {
    loading.value = true
    error.value = null
    try {
      await task()
    } catch (e) {
      error.value = e instanceof ApiError ? e.detail : 'Error inesperado'
    } finally {
      loading.value = false
    }
  }

  const loadProfiles = () =>
    run(async () => {
      profiles.value = await api.fetchProfiles()
    })

  const loadSummary = () =>
    run(async () => {
      summary.value = await api.fetchSummary()
    })

  const loadFirst = (limit = DEFAULT_LIMIT) =>
    run(async () => {
      pageSize.value = limit
      const page = await api.fetchMatches(limit)
      matches.value = page.items
      nextCursor.value = page.nextCursor
    })

  async function loadMore(): Promise<void> {
    const cursor = nextCursor.value
    if (cursor === null || loading.value) return
    await run(async () => {
      const page = await api.fetchMatches(pageSize.value, cursor)
      const known = new Set(matches.value.map((m) => m.id))
      matches.value = [...matches.value, ...page.items.filter((m) => !known.has(m.id))]
      nextCursor.value = page.nextCursor
    })
  }

  // Parallel loads share loading/error flags, so run them via independent calls.
  async function loadDashboard(): Promise<void> {
    const results = await Promise.allSettled([api.fetchProfiles(), api.fetchSummary(), api.fetchMatches(5)])
    loading.value = false
    const [p, s, m] = results
    if (p.status === 'fulfilled') profiles.value = p.value
    if (s.status === 'fulfilled') summary.value = s.value
    if (m.status === 'fulfilled') {
      pageSize.value = 5
      matches.value = m.value.items
      nextCursor.value = m.value.nextCursor
    }
    const failed = results.find((r): r is PromiseRejectedResult => r.status === 'rejected')
    error.value = failed ? (failed.reason instanceof ApiError ? failed.reason.detail : 'Error inesperado') : null
  }

  return { profiles, summary, matches, nextCursor, loading, error, hasMore, loadProfiles, loadSummary, loadFirst, loadMore, loadDashboard }
})
