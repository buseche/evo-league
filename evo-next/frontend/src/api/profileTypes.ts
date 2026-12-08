export interface StatLine {
  won: number
  drawn: number
  lost: number
  disconnects: number
  games: number
  winPercent: number
  dcPercent: number
}

export interface SixProfile {
  name: string
  points: number
  rating: number
  season: StatLine
  total: StatLine
}

export interface TournamentRecord {
  entered: number
  played: number
  won: number
  drawn: number
  lost: number
}

export interface PublicProfile {
  id: number
  name: string
  sixProfiles: SixProfile[]
  tournamentRecord: TournamentRecord
}

export interface TeamPick {
  index: number
  name: string
  abbr: string
}

export interface Trophies {
  seasonMedals: Array<{ season: number; position: number }>
  tournamentTitles: Array<{ tournamentId: number; name: string; position: number }>
  awards: Array<{ type: string; title: string; image: string }>
}

export interface Sanction {
  type: string
  reason: string
  expiresAt: string | null
  forumLink: string | null
}

export interface OwnerProfile extends PublicProfile {
  alias: string
  message: string
  nationality: string
  country: string
  favTeams: [TeamPick | null, TeamPick | null]
  avatarUrl: string | null
  // Owner-only, formatted XXXX-XXXX-XXXX-XXXX-XXXX; null when none is stored.
  serial: string | null
  trophies: Trophies
  sanction: Sanction | null
}

export interface SerialChange {
  serial: string
  password: string
}

// Full replace on the server: omitted fields are cleared.
export interface ProfileUpdate {
  alias: string
  message: string
  nationality: string
  country: string
  favTeam1?: number
  favTeam2?: number
}

export interface AvatarState {
  avatarUrl: string | null
}
