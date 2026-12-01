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
