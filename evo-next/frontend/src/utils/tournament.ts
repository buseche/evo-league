import type { EmblemRef } from '@/utils/emblem'
import type { TournamentEntry, TournamentMatch, TournamentStatus, TournamentTie } from '@/api/types'

export const STATUS_LABEL: Record<TournamentStatus, string> = {
  draft: 'Borrador',
  groups: 'Fase de grupos',
  final_league: 'Liguilla final',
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

// Only entries whose team has an emblem; needs the tournament's patch to address the image.
export function entryEmblems(patchId: number | null, entries: TournamentEntry[]): Record<number, EmblemRef> {
  if (patchId === null) return {}
  const out: Record<number, EmblemRef> = {}
  for (const e of entries) {
    if (e.teamIndex !== null && e.emblemVersion) out[e.id] = { patchId, teamIndex: e.teamIndex, version: e.emblemVersion }
  }
  return out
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

export const phase1Title = (numGroups: number, label: string): string => (numGroups === 1 ? 'Clasificación' : `Grupo ${label}`)

const goalsOf = (entryId: number | null, legs: TournamentMatch[]): number =>
  legs.reduce((sum, l) => sum + (l.homeEntryId === entryId ? (l.homeScore ?? 0) : (l.awayScore ?? 0)), 0)

// Goals each side of `leg` scored in the tie's other played legs (earlier and later, so a corrected
// first leg still sees a played second leg); undefined while an earlier leg is unplayed.
export function priorGoals(legs: TournamentMatch[], leg: TournamentMatch): { home: number; away: number } | undefined {
  if (legs.some((l) => l.leg < leg.leg && l.status !== 'played')) return undefined
  const others = legs.filter((l) => l.id !== leg.id && l.status === 'played')
  return { home: goalsOf(leg.homeEntryId, others), away: goalsOf(leg.awayEntryId, others) }
}

// True when no other leg of the tie is pending, so saving `leg` decides the whole tie.
export const tieSettled = (legs: TournamentMatch[], leg: TournamentMatch): boolean =>
  legs.every((l) => l.id === leg.id || l.status === 'played')

// Leg scores are stored per leg home/away; the tie card shows them from leg 1's point of view.
export function legScoreLabel(tie: TournamentTie, leg: TournamentMatch): string {
  const name = leg.leg === 1 ? 'Ida' : 'Vuelta'
  if (leg.status !== 'played') return `${name} vs`
  const swapped = leg.homeEntryId !== tie.homeEntryId
  const [h, a] = swapped ? [leg.awayScore, leg.homeScore] : [leg.homeScore, leg.awayScore]
  return `${name} ${h} - ${a}`
}

export const decidedOnPenalties = (tie: TournamentTie): boolean =>
  tie.winnerEntryId !== null && tie.homeAggregate !== null && tie.homeAggregate === tie.awayAggregate

export function groupTiesByRound(ties: TournamentTie[]): [number, TournamentTie[]][] {
  const map = new Map<number, TournamentTie[]>()
  for (const t of ties) map.set(t.round, [...(map.get(t.round) ?? []), t])
  return [...map.entries()].sort((a, b) => a[0] - b[0]).map(([r, ts]) => [r, [...ts].sort((a, b) => a.slot - b.slot)])
}
