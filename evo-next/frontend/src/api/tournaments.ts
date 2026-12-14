import { apiDelete, apiGet, apiPost, apiPut } from './client'
import type { AdminPlayer, EntryInput, MyTournament, NewTournament, ScorePayload, TournamentDetail, TournamentSummary } from './types'

export const fetchTournaments = () => apiGet<TournamentSummary[]>('/api/tournaments')
export const fetchTournament = (id: number) => apiGet<TournamentDetail>(`/api/tournaments/${id}`)
export const fetchMyTournaments = () => apiGet<MyTournament[]>('/api/me/tournaments')

export const searchPlayers = (q: string) => apiGet<AdminPlayer[]>(`/api/admin/players?q=${encodeURIComponent(q)}`)
export const createTournament = (body: NewTournament) => apiPost<TournamentSummary>('/api/admin/tournaments', body)
export const deleteTournament = (id: number) => apiDelete<void>(`/api/admin/tournaments/${id}`)
export const resetTournament = (id: number) => apiPost<TournamentDetail>(`/api/admin/tournaments/${id}/reset`)
export const setEntries = (id: number, entries: EntryInput[]) =>
  apiPut<unknown>(`/api/admin/tournaments/${id}/entries`, { entries })
export const drawTournament = (id: number, mode: 'random' | 'seeded') =>
  apiPost<unknown>(`/api/admin/tournaments/${id}/draw`, { mode })
export const saveScore = (id: number, matchId: number, body: ScorePayload) =>
  apiPut<TournamentDetail>(`/api/admin/tournaments/${id}/matches/${matchId}`, body)
export const advanceTournament = (id: number) => apiPost<TournamentDetail>(`/api/admin/tournaments/${id}/advance`)
