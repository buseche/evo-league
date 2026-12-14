import type { MatchSettings } from '@/api/types'

export interface SettingEntry {
  label: string
  value: string
}

// Labels mirror the legacy http/sixserver/game.php. Anything not decoded there stays raw
// because the PES6 enumerations are not documented in this repo.
const MATCH_TIME_MINUTES = [5, 10, 15, 20, 25, 30]

function matchTime(n: number): string {
  const minutes = MATCH_TIME_MINUTES[n]
  return minutes === undefined ? '?' : `${minutes} minutos`
}

// The legacy page treats 1 as yes for extra time but 0 as yes for penalties and injuries.
function yesNo(n: number, yesValue: 0 | 1): string {
  if (n === 0 || n === 1) return n === yesValue ? 'Sí' : 'No'
  return '?'
}

function duration(seconds: number): string {
  const total = Math.max(0, Math.trunc(seconds))
  const mm = Math.floor(total / 60)
  const ss = String(total % 60).padStart(2, '0')
  return `${mm}:${ss}`
}

export function settingsEntries(s: MatchSettings): SettingEntry[] {
  return [
    { label: 'Duración real', value: duration(s.durationSeconds) },
    { label: 'Tiempo de partido', value: matchTime(s.matchTime) },
    { label: 'Prórroga', value: yesNo(s.extraTime, 1) },
    { label: 'Penales', value: yesNo(s.penalties, 0) },
    { label: 'Lesiones', value: yesNo(s.injuries, 0) },
    { label: 'Pausas', value: String(s.pauses) },
    { label: 'Sustituciones máx.', value: String(s.maxSubstitutions) },
    { label: 'Límite de tiempo', value: String(s.timeLimit) },
    { label: 'Condición', value: String(s.condition) },
    { label: 'Hora del día', value: String(s.timeOfDay) },
    { label: 'Temporada', value: String(s.season) },
    { label: 'Clima', value: String(s.weather) },
  ]
}
