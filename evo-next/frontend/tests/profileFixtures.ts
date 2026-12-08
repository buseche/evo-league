import type { OwnerProfile, PublicProfile, SixProfile, StatLine } from '@/api/profileTypes'

const line = (over: Partial<StatLine> = {}): StatLine => ({
  won: 6, drawn: 2, lost: 2, disconnects: 0, games: 10, winPercent: 60, dcPercent: 0, ...over,
})

export const sixProfile = (name = 'ike-six', over: Partial<SixProfile> = {}): SixProfile => ({
  name, points: 1500, rating: 1432, season: line(), total: line({ won: 30, games: 50, winPercent: 60 }), ...over,
})

export const publicProfile = (over: Partial<PublicProfile> = {}): PublicProfile => ({
  id: 5,
  name: 'ike',
  sixProfiles: [sixProfile()],
  tournamentRecord: { entered: 3, played: 12, won: 7, drawn: 3, lost: 2 },
  ...over,
})

export const ownerProfile = (over: Partial<OwnerProfile> = {}): OwnerProfile => ({
  ...publicProfile(),
  alias: 'Zizou',
  message: 'hola',
  nationality: 'Spain',
  country: 'Chile',
  favTeams: [{ index: 0, name: 'Alpha', abbr: 'ALP' }, null],
  avatarUrl: null,
  serial: 'ABCD-EFGH-IJKL-MNOP-QRST',
  trophies: { seasonMedals: [], tournamentTitles: [], awards: [] },
  sanction: null,
  ...over,
})
