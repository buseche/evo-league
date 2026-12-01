import type { Lobby, RunningLobby } from '@/api/types'

type Comparable = Pick<Lobby, 'name' | 'type' | 'showMatches' | 'checkRosterHash'>

export const sameLobby = (a: Comparable | undefined, b: Comparable | undefined): boolean =>
  !!a && !!b && a.name === b.name && a.type === b.type && a.showMatches === b.showMatches && a.checkRosterHash === b.checkRosterHash

// Position is the lobby number the game shows, so a row is "different" when the slot holds another lobby.
export function differingPositions(configured: readonly Lobby[], running: readonly RunningLobby[]): Set<number> {
  const out = new Set<number>()
  const max = Math.max(configured.length, running.length)
  for (let i = 0; i < max; i++) if (!sameLobby(configured[i], running[i])) out.add(i + 1)
  return out
}

export const runningMatches = (configured: readonly Lobby[], running: readonly RunningLobby[]): boolean =>
  running.length > 0 && differingPositions(configured, running).size === 0
