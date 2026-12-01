export interface Envelope<T> {
  ok: true
  data: T
}

// RFC 7807 problem details
export interface Problem {
  type: string
  title: string
  status: number
  detail?: string
}

export interface SessionUser {
  id: number
  name: string
  isAdmin: boolean
}

export interface RegisterResult {
  id: number
  name: string
  approved: boolean
}

export interface PlayerProfile {
  id: number
  name: string
  rating: number
  points: number
  rank: number
  disconnects: number
  secondsPlayed: number
}

export type MatchResult = 'W' | 'D' | 'L'

export interface MatchItem {
  id: number
  playedAt: string
  lobbyName: string
  minutes: number
  myProfileId: number
  myProfileName: string
  isHome: boolean
  homeScore: number
  awayScore: number
  result: MatchResult
  pointsDiff: number
  ratingDiff: number
  homePlayers: string[]
  awayPlayers: string[]
  homeTeam: string | null
  awayTeam: string | null
}

export interface MatchPage {
  items: MatchItem[]
  nextCursor: number | null
}

export interface PlayerSummary {
  played: number
  won: number
  drawn: number
  lost: number
  goalsFor: number
  goalsAgainst: number
}

export type TournamentStatus = 'draft' | 'groups' | 'knockout' | 'finished'

export interface TournamentSummary {
  id: number
  name: string
  status: TournamentStatus
  numGroups: number
  qualifiersPerGroup: number
  groupLegs: 1 | 2
  startsAt: string | null
  entryCount: number
}

export interface TournamentEntry {
  id: number
  playerId: number
  playerName: string
  groupLabel: string | null
  seed: number | null
}

export interface TournamentMatch {
  id: number
  stage: 'group' | 'knockout'
  groupLabel: string | null
  round: number
  slot: number
  homeEntryId: number | null
  awayEntryId: number | null
  homeScore: number | null
  awayScore: number | null
  winnerEntryId: number | null
  status: 'pending' | 'played'
  source: 'auto' | 'manual' | null
  playedAt: string | null
}

export interface StandingRow {
  entryId: number
  played: number
  won: number
  drawn: number
  lost: number
  gf: number
  ga: number
  gd: number
  points: number
  position: number
}

export interface TournamentDetail {
  tournament: TournamentSummary
  entries: TournamentEntry[]
  matches: TournamentMatch[]
  standings: Record<string, StandingRow[]>
  champion: number | null
}

export interface MyTournament {
  id: number
  name: string
  status: TournamentStatus
  groupLabel: string | null
  myEntryId: number
}

export interface AdminPlayer {
  id: number
  name: string
}

export interface NewTournament {
  name: string
  numGroups: number
  qualifiersPerGroup: number
  groupLegs: 1 | 2
  startsAt?: string
}

export interface ScorePayload {
  homeScore: number
  awayScore: number
  penaltiesWinner?: 'home' | 'away'
}
