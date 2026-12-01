export const DIVISIONS = ['A', '3B', '3A', '2', '1'] as const
export type Division = (typeof DIVISIONS)[number]
export type LobbyKind = 'open' | 'noStats' | 'restricted'

export interface ParsedLobbyType {
  kind: LobbyKind
  divisions: Division[]
}

const isDivision = (v: string): v is Division => (DIVISIONS as readonly string[]).includes(v)

// Canonical order keeps equal sets comparable as strings (pending-diff relies on it).
const canonical = (divs: Iterable<string>): Division[] => {
  const set = new Set(divs)
  return DIVISIONS.filter((d) => set.has(d))
}

export function parseLobbyType(type: string): ParsedLobbyType {
  if (type === 'open') return { kind: 'open', divisions: [] }
  if (type === 'noStats') return { kind: 'noStats', divisions: [] }
  const divisions = canonical(type.split(',').map((s) => s.trim()).filter(isDivision))
  return divisions.length ? { kind: 'restricted', divisions } : { kind: 'open', divisions: [] }
}

export function serializeLobbyType(kind: LobbyKind, divisions: readonly string[] = []): string {
  if (kind !== 'restricted') return kind
  return canonical(divisions).join(',')
}

export function lobbyTypeLabel(type: string): string {
  const parsed = parseLobbyType(type)
  if (parsed.kind === 'open') return 'Abierto'
  if (parsed.kind === 'noStats') return 'Sin estadísticas'
  return `Restringido: ${parsed.divisions.join(', ')}`
}

export function lobbyTypeBadge(type: string): string {
  const kind = parseLobbyType(type).kind
  return kind === 'open' ? 'badge-success' : kind === 'noStats' ? 'badge-secondary' : 'badge-info'
}
