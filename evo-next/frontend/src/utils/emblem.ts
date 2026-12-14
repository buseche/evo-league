import type { EmblemImportItem, EmblemProposal } from '@/api/types'

// football-logos.cc requires this credit wherever its logos appear.
export const EMBLEM_CREDIT = 'Emblemas: football-logos.cc'
export const EMBLEM_SOURCE_URL = 'https://football-logos.cc'
// Must not exceed the backend cap per request.
export const IMPORT_CHUNK = 25
// Below this the match is a suggestion the admin should look at, so it is not pre-selected.
export const AUTO_SELECT_MIN = 0.85

export interface EmblemRef {
  patchId: number
  teamIndex: number
  version: string
}

export interface ReviewChoice {
  include: boolean
  candidate: number
}

// `v` is the content hash: a replaced emblem gets a new URL, so the browser cache never goes stale.
export function emblemUrl(ref: EmblemRef): string {
  return `/api/patches/${ref.patchId}/teams/${ref.teamIndex}/emblem?v=${encodeURIComponent(ref.version)}`
}

export function initialSelection(proposals: EmblemProposal[]): Record<number, ReviewChoice> {
  return Object.fromEntries(
    proposals.map((p) => [p.teamIndex, { include: (p.candidates[0]?.score ?? 0) >= AUTO_SELECT_MIN, candidate: 0 }]),
  )
}

export function selectedItems(proposals: EmblemProposal[], selection: Record<number, ReviewChoice>): EmblemImportItem[] {
  const items: EmblemImportItem[] = []
  for (const p of proposals) {
    const choice = selection[p.teamIndex]
    const candidate = choice?.include ? p.candidates[choice.candidate] : undefined
    if (candidate) items.push({ teamIndex: p.teamIndex, sourcePageUrl: candidate.sourcePageUrl })
  }
  return items
}

export function chunk<T>(items: T[], size: number): T[][] {
  const out: T[][] = []
  for (let i = 0; i < items.length; i += size) out.push(items.slice(i, i + size))
  return out
}

const REASONS: Record<string, string> = {
  team_not_found: 'El equipo ya no existe',
  not_in_catalogue: 'La página ya no está en el catálogo',
  download_failed: 'No se pudo descargar la imagen',
  not_png: 'El archivo descargado no es un PNG válido',
  too_large: 'La imagen es demasiado grande',
  network: 'Se interrumpió la conexión',
}

export const reasonLabel = (reason: string | null): string => (reason ? (REASONS[reason] ?? 'Error desconocido') : '')

export const scorePercent = (score: number): string => `${Math.round(score * 100)}%`
