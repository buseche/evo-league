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
    settings: null,
    ...over,
  }
}

export function jsonResponse(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(status >= 400 ? data : { ok: true, data }), {
    status,
    headers: { 'Content-Type': status >= 400 ? 'application/problem+json' : 'application/json' },
  })
}

import type { StandingRow, TournamentDetail, TournamentMatch, TournamentTie } from '@/api/types'

export function tMatch(id: number, over: Partial<TournamentMatch> = {}): TournamentMatch {
  return {
    id, stage: 'group', groupLabel: 'A', round: 1, slot: 1, leg: 1, homeEntryId: 1, awayEntryId: 2,
    homeScore: null, awayScore: null, winnerEntryId: null, status: 'pending', source: null, playedAt: null,
    ...over,
  }
}

// Mirrors the backend: sides come from leg 1, aggregates sum the played legs.
export function tie(legs: TournamentMatch[], over: Partial<TournamentTie> = {}): TournamentTie {
  const first = legs[0]!
  const played = legs.filter((l) => l.status === 'played')
  const goals = (entryId: number | null) =>
    played.length === 0
      ? null
      : played.reduce((sum, l) => sum + (l.homeEntryId === entryId ? (l.homeScore ?? 0) : (l.awayScore ?? 0)), 0)
  return {
    round: first.round, slot: first.slot, homeEntryId: first.homeEntryId, awayEntryId: first.awayEntryId,
    homeAggregate: goals(first.homeEntryId), awayAggregate: goals(first.awayEntryId),
    winnerEntryId: legs[legs.length - 1]!.winnerEntryId, legs, ...over,
  }
}

export function standing(entryId: number, position: number, over: Partial<StandingRow> = {}): StandingRow {
  return { entryId, played: 1, won: 1, drawn: 0, lost: 0, gf: 2, ga: 1, gd: 1, points: 3, position, ...over }
}

export function detailFixture(over: Partial<TournamentDetail> = {}): TournamentDetail {
  const base: TournamentDetail = {
    tournament: { id: 7, name: 'Copa Evo', status: 'knockout', numGroups: 1, qualifiersPerGroup: 2, groupLegs: 1, startsAt: null, entryCount: 4, patchId: null, patchName: null, finalFormat: 'knockout', knockoutLegs: 1, finalLegs: 1, finalLeagueLegs: 1, thirdPlace: false, groupStage: true },
    entries: [1, 2, 3, 4].map((i) => ({ id: i, playerId: 100 + i, playerName: `P${i}`, groupLabel: 'A', seed: i, teamIndex: null, teamName: null, emblemVersion: null })),
    matches: [
      tMatch(1, { homeScore: 2, awayScore: 1, winnerEntryId: 1, status: 'played', source: 'auto' }),
      tMatch(2, { homeEntryId: 3, awayEntryId: 4, slot: 2 }),
      tMatch(3, { stage: 'knockout', groupLabel: null, round: 1, homeEntryId: 1, awayEntryId: 3, homeScore: 1, awayScore: 0, winnerEntryId: 1, status: 'played' }),
      tMatch(4, { stage: 'knockout', groupLabel: null, round: 2, homeEntryId: 1, awayEntryId: null }),
    ],
    standings: { A: [standing(1, 1), standing(2, 2), standing(3, 3, { points: 0 }), standing(4, 4, { points: 0 })] },
    champion: null,
    finalStandings: [],
    ties: [],
    thirdPlace: null,
    podium: null,
  }
  const ties = base.matches.filter((m) => m.stage === 'knockout').map((m) => tie([m]))
  return { ...base, ties, ...over }
}

export const serverStatusFixture = { onlineUsers: 12, maintenance: false, season: 3 }

import type { LobbiesState, Lobby, RunningLobby } from '@/api/types'

export const lobby = (id: number, position: number, over: Partial<Lobby> = {}): Lobby => ({
  id, position, name: `Lobby ${id}`, type: 'open', showMatches: true, checkRosterHash: false, ...over,
})
export const running = (position: number, over: Partial<RunningLobby> = {}): RunningLobby => ({
  position, name: `Lobby ${position}`, type: 'open', showMatches: true, checkRosterHash: false, source: 'db', ...over,
})
export const stateFixture = (over: Partial<LobbiesState> = {}): LobbiesState => ({
  lobbies: [lobby(1, 1), lobby(2, 2), lobby(3, 3)],
  running: [running(1), running(2), running(3)],
  pending: false, runningStartedAt: '2026-03-05T14:30:00Z', restartConfigured: true, ...over,
})
