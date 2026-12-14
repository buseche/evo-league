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
  roles: string[]
  permissions: string[]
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

// Raw Sixserver values; see utils/matchSettings.ts for which ones have a verified label.
export interface MatchSettings {
  durationSeconds: number
  matchTime: number
  timeLimit: number
  pauses: number
  condition: number
  injuries: number
  maxSubstitutions: number
  extraTime: number
  penalties: number
  timeOfDay: number
  season: number
  weather: number
}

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
  settings: MatchSettings | null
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

export type TournamentStatus = 'draft' | 'groups' | 'final_league' | 'knockout' | 'finished'
export type FinalFormat = 'none' | 'knockout' | 'league'
export type MatchStage = 'group' | 'final_league' | 'knockout' | 'third_place'

export interface TournamentSummary {
  id: number
  name: string
  status: TournamentStatus
  numGroups: number
  qualifiersPerGroup: number
  groupLegs: 1 | 2
  startsAt: string | null
  entryCount: number
  patchId: number | null
  patchName: string | null
  finalFormat: FinalFormat
  knockoutLegs: 1 | 2
  finalLegs: 1 | 2
  finalLeagueLegs: 1 | 2
  thirdPlace: boolean
  // false = pure knockout: no group stage, standings stay empty.
  groupStage: boolean
}

export interface TournamentEntry {
  id: number
  playerId: number
  playerName: string
  groupLabel: string | null
  seed: number | null
  teamIndex: number | null
  teamName: string | null
  // Content hash of the team's emblem; null when it has none.
  emblemVersion: string | null
}

export interface TournamentMatch {
  id: number
  stage: MatchStage
  groupLabel: string | null
  round: number
  slot: number
  leg: number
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
  finalStandings: StandingRow[]
  ties: TournamentTie[]
  thirdPlace: TournamentTie | null
  podium: Podium | null
}

// Sides come from leg 1; aggregates sum the played legs and stay null until one is played.
export interface TournamentTie {
  round: number
  slot: number
  homeEntryId: number | null
  awayEntryId: number | null
  homeAggregate: number | null
  awayAggregate: number | null
  winnerEntryId: number | null
  legs: TournamentMatch[]
}

export interface Podium {
  first: number | null
  second: number | null
  third: number | null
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
  groupStage?: boolean
  numGroups?: number
  qualifiersPerGroup?: number
  groupLegs?: 1 | 2
  finalFormat?: FinalFormat
  knockoutLegs?: 1 | 2
  finalLegs?: 1 | 2
  finalLeagueLegs?: 1 | 2
  thirdPlace?: boolean
  startsAt?: string
  patchId?: number
}

export interface ScorePayload {
  homeScore: number
  awayScore: number
  penaltiesWinner?: 'home' | 'away'
}

export interface EntryInput {
  playerId: number
  teamIndex: number | null
}

export type PatchFormat = 'of' | 'csv' | 'json'
export type TeamKind = 'club' | 'national'

export interface PatchTeam {
  index: number
  name: string
  abbr: string
  kind: TeamKind
  renamed: boolean
  hasEmblem: boolean
  emblemVersion: string | null
}

export interface PatchTeamRename {
  name: string
  abbr?: string
}

export interface PatchSummary {
  id: number
  name: string
  sixPatchHash: string | null
  importedAt: string
  teamCount: number
  playerCount: number
}

export interface PatchPreview {
  format: PatchFormat
  teamCount: number
  playerCount: number
  teams: PatchTeam[]
  warnings: string[]
}

export interface PatchImportParams {
  format: PatchFormat
  name: string
  sixPatchHash?: string
}

export interface ServerStatus {
  onlineUsers: number
  maintenance: boolean
  season: number
}

export interface Lobby {
  id: number
  position: number
  name: string
  type: string
  showMatches: boolean
  checkRosterHash: boolean
}

export interface LobbyInput {
  name: string
  type: string
  showMatches: boolean
  checkRosterHash: boolean
}

export interface RunningLobby {
  position: number
  name: string
  type: string
  showMatches: boolean
  checkRosterHash: boolean
  source: 'db' | 'yaml'
}

export interface LobbiesState {
  lobbies: Lobby[]
  running: RunningLobby[]
  pending: boolean
  runningStartedAt: string | null
  restartConfigured: boolean
}

export interface RestartResult {
  accepted: boolean
  onlineUsers: number
}

export interface Branding {
  siteName: string
  hasLogo: boolean
  logoVersion: string | null
}

export interface LogoUploadResult {
  hasLogo: true
  logoVersion: string
}

export type SetupCheckStatus = 'ok' | 'warn' | 'fail'

export interface SetupCheck {
  key: string
  label: string
  status: SetupCheckStatus
  detail: string
}

export interface SetupChecks {
  checks: SetupCheck[]
  canContinue: boolean
}

export interface SetupCompletePayload {
  token: string
  name: string
  password: string
  serial?: string
}

export interface SecurityStatus {
  defaultAdminActive: boolean
  sixserverAdminPasswordDefault: boolean
}

export interface Guide {
  title: string
  body: string
  updatedAt: string | null
}

export interface GuideImageResult {
  id: number
  url: string
}

export interface EmblemCandidate {
  name: string
  sourcePageUrl: string
  previewUrl: string
  score: number
}

export interface EmblemProposal {
  teamIndex: number
  name: string
  abbr: string
  kind: TeamKind
  candidates: EmblemCandidate[]
}

export interface EmblemImportItem {
  teamIndex: number
  sourcePageUrl: string
}

export interface EmblemImportResult {
  teamIndex: number
  stored: boolean
  reason: string | null
}

export interface EmblemImportSummary {
  stored: number
  failed: number
  results: EmblemImportResult[]
}
