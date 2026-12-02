import type { FinalFormat, NewTournament } from '@/api/types'

export type PhaseFormat = 'league' | 'groups' | 'knockout'
export type Legs = 1 | 2

export interface TournamentFormInput {
  name: string
  format: PhaseFormat
  numGroups: number
  qualifiersPerGroup: number
  groupLegs: Legs
  finalFormat: FinalFormat
  knockoutLegs: Legs
  finalLegs: Legs
  finalLeagueLegs: Legs
  thirdPlace: boolean
  startsAt: string
  patchId: number | null
}

export type FormErrors = Partial<Record<'name' | 'numGroups' | 'qualifiersPerGroup' | 'finalFormat' | 'thirdPlace', string>>

const hasFinalPhase = (f: TournamentFormInput) => f.finalFormat !== 'none'
const groupCount = (f: TournamentFormInput) => (f.format === 'league' ? 1 : f.numGroups)

// Keeps the selectors coherent: a league is one group; several groups always need a final phase.
export function normalizeForm(f: TournamentFormInput): TournamentFormInput {
  if (f.format === 'knockout') return { ...f, finalFormat: 'knockout' }
  if (f.format === 'league') return { ...f, numGroups: 1 }
  return {
    ...f,
    numGroups: f.numGroups < 2 ? 2 : f.numGroups,
    finalFormat: f.finalFormat === 'none' ? 'knockout' : f.finalFormat,
  }
}

function validateQualifiers(f: TournamentFormInput, errors: FormErrors): void {
  if (!hasFinalPhase(f)) return
  const q = f.qualifiersPerGroup
  if (!Number.isInteger(q) || q < 1 || q > 4) {
    errors.qualifiersPerGroup = 'Entre 1 y 4 clasificados por grupo'
    return
  }
  const total = groupCount(f) * q
  if (total < 2) errors.qualifiersPerGroup = 'Se necesitan al menos 2 clasificados en total'
  else if (f.finalFormat === 'knockout' && f.thirdPlace && total < 4) {
    errors.thirdPlace = 'El tercer puesto necesita al menos 4 clasificados'
  }
}

export function validateTournamentForm(f: TournamentFormInput): FormErrors {
  const errors: FormErrors = {}
  if (!f.name.trim()) errors.name = 'El nombre es obligatorio'
  // Third place needs 4 entries, known only at draw time, so the backend 422 covers it.
  if (f.format === 'knockout') return errors
  if (f.format === 'groups' && (!Number.isInteger(f.numGroups) || f.numGroups < 2 || f.numGroups > 8)) {
    errors.numGroups = 'Entre 2 y 8 grupos'
  }
  if (f.finalFormat === 'none' && groupCount(f) !== 1) {
    errors.finalFormat = 'Sin fase final se necesita un solo grupo (liga)'
  }
  validateQualifiers(f, errors)
  return errors
}

function finalPhaseFields(f: TournamentFormInput): Partial<NewTournament> {
  if (f.finalFormat === 'knockout') {
    return { knockoutLegs: f.knockoutLegs, finalLegs: f.finalLegs, thirdPlace: f.thirdPlace }
  }
  if (f.finalFormat === 'league') return { finalLeagueLegs: f.finalLeagueLegs }
  return {}
}

function knockoutOnlyPayload(f: TournamentFormInput): NewTournament {
  return {
    name: f.name.trim(), groupStage: false, finalFormat: 'knockout',
    knockoutLegs: f.knockoutLegs, finalLegs: f.finalLegs, thirdPlace: f.thirdPlace,
  }
}

export function toPayload(f: TournamentFormInput): NewTournament {
  const body: NewTournament = f.format === 'knockout' ? knockoutOnlyPayload(f) : groupsPayload(f)
  if (f.startsAt) body.startsAt = new Date(f.startsAt).toISOString()
  if (f.patchId !== null) body.patchId = f.patchId
  return body
}

function groupsPayload(f: TournamentFormInput): NewTournament {
  return {
    name: f.name.trim(),
    numGroups: groupCount(f),
    // The backend ignores qualifiers without a final phase, but still range-checks them.
    qualifiersPerGroup: hasFinalPhase(f) ? f.qualifiersPerGroup : 1,
    groupLegs: f.groupLegs,
    finalFormat: f.finalFormat,
    ...finalPhaseFields(f),
  }
}
