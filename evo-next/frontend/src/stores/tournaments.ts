import { ref } from 'vue'
import { defineStore } from 'pinia'
import { ApiError } from '@/api/client'
import * as api from '@/api/tournaments'
import type { EntryInput, MyTournament, NewTournament, ScorePayload, TournamentDetail, TournamentSummary } from '@/api/types'

export const useTournamentsStore = defineStore('tournaments', () => {
  const list = ref<TournamentSummary[]>([])
  const detail = ref<TournamentDetail | null>(null)
  const myTournaments = ref<MyTournament[]>([])
  const loading = ref(false)
  const error = ref<string | null>(null)

  // Returns false on failure so callers can keep form state; the message lands in `error`.
  async function run(task: () => Promise<void>): Promise<boolean> {
    loading.value = true
    error.value = null
    try {
      await task()
      return true
    } catch (e) {
      error.value = e instanceof ApiError ? e.detail : 'Error inesperado'
      return false
    } finally {
      loading.value = false
    }
  }

  const loadList = () =>
    run(async () => {
      list.value = await api.fetchTournaments()
    })

  const loadDetail = (id: number) =>
    run(async () => {
      detail.value = await api.fetchTournament(id)
    })

  const loadMine = () =>
    run(async () => {
      const mine = await api.fetchMyTournaments()
      myTournaments.value = Array.isArray(mine) ? mine : []
    })

  const create = (body: NewTournament) =>
    run(async () => {
      const created = await api.createTournament(body)
      list.value = [created, ...list.value]
    })

  const remove = (id: number) =>
    run(async () => {
      await api.deleteTournament(id)
      list.value = list.value.filter((t) => t.id !== id)
    })

  // Back to draft: the response is the draft detail; the list row follows without a refetch.
  const reset = (id: number) =>
    run(async () => {
      const draft = await api.resetTournament(id)
      detail.value = draft
      list.value = list.value.map((t) => (t.id === id ? { ...t, status: draft.tournament.status } : t))
    })

  // Entries and draw responses are not guaranteed to be a detail, so refetch.
  const saveEntries = (id: number, entries: EntryInput[]) =>
    run(async () => {
      await api.setEntries(id, entries)
      detail.value = await api.fetchTournament(id)
    })

  const draw = (id: number, mode: 'random' | 'seeded') =>
    run(async () => {
      await api.drawTournament(id, mode)
      detail.value = await api.fetchTournament(id)
    })

  const saveScore = (id: number, matchId: number, body: ScorePayload) =>
    run(async () => {
      detail.value = await api.saveScore(id, matchId, body)
    })

  const advance = (id: number) =>
    run(async () => {
      detail.value = await api.advanceTournament(id)
    })

  return { list, detail, myTournaments, loading, error, loadList, loadDetail, loadMine, create, remove, reset, saveEntries, draw, saveScore, advance }
})
