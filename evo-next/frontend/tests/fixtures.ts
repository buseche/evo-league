import type { MatchItem } from '@/api/types'

export function match(id: number, over: Partial<MatchItem> = {}): MatchItem {
  return {
    id,
    playedAt: '2026-03-05T14:30:00Z',
    lobbyName: 'Lobby',
    minutes: 10,
    myProfileId: 1,
    myProfileName: 'ike',
    isHome: true,
    homeScore: 2,
    awayScore: 1,
    result: 'W',
    pointsDiff: 3,
    ratingDiff: 12,
    homePlayers: ['ike'],
    awayPlayers: ['rival'],
    homeTeam: 'Brasil',
    awayTeam: 'Chile',
    ...over,
  }
}

export function jsonResponse(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(status >= 400 ? data : { ok: true, data }), {
    status,
    headers: { 'Content-Type': status >= 400 ? 'application/problem+json' : 'application/json' },
  })
}
