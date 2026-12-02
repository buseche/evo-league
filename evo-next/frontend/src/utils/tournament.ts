import type { TournamentEntry, TournamentMatch, TournamentStatus } from '@/api/types'

export const STATUS_LABEL: Record<TournamentStatus, string> = {
  draft: 'Borrador',
  groups: 'Fase de grupos',
  knockout: 'Eliminatoria',
  finished: 'Finalizado',
}

export function entryNames(entries: TournamentEntry[]): Record<number, string> {
  return Object.fromEntries(entries.map((e) => [e.id, e.playerName]))
}

// Only entries with a team appear, so the UI can skip the suffix by key lookup.
export function entryTeams(entries: TournamentEntry[]): Record<number, string> {
  return Object.fromEntries(entries.filter((e) => e.teamName).map((e) => [e.id, e.teamName as string]))
}

export function entryPlayerIds(entries: TournamentEntry[]): Record<number, number> {
  return Object.fromEntries(entries.map((e) => [e.id, e.playerId]))
}

export function nameOf(names: Record<number, string>, id: number | null): string {
  return id === null ? 'Por definir' : (names[id] ?? `#${id}`)
}

export function roundLabel(round: number, totalRounds: number): string {
  const fromEnd = totalRounds - round
  if (fromEnd === 0) return 'Final'
  if (fromEnd === 1) return 'Semifinales'
  if (fromEnd === 2) return 'Cuartos de final'
  return `Ronda ${round}`
}

export function groupByRound(matches: TournamentMatch[]): [number, TournamentMatch[]][] {
  const map = new Map<number, TournamentMatch[]>()
  for (const m of matches) map.set(m.round, [...(map.get(m.round) ?? []), m])
  return [...map.entries()].sort((a, b) => a[0] - b[0]).map(([r, ms]) => [r, [...ms].sort((a, b) => a.slot - b.slot)])
}
