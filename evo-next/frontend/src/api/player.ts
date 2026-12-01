import { apiGet } from './client'
import type { MatchPage, PlayerProfile, PlayerSummary } from './types'

export const fetchProfiles = () => apiGet<PlayerProfile[]>('/api/me/profiles')

export const fetchSummary = () => apiGet<PlayerSummary>('/api/me/summary')

export function fetchMatches(limit?: number, cursor?: number): Promise<MatchPage> {
  const params = new URLSearchParams()
  if (cursor !== undefined) params.set('cursor', String(cursor))
  if (limit !== undefined) params.set('limit', String(limit))
  const qs = params.toString()
  return apiGet<MatchPage>(`/api/me/matches${qs ? `?${qs}` : ''}`)
}
