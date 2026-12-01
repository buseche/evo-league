import type { NewTournament } from '@/api/types'

export interface TournamentFormInput {
  name: string
  numGroups: number
  qualifiersPerGroup: number
  groupLegs: 1 | 2
  startsAt: string
  patchId: number | null
}

export type FormErrors = Partial<Record<'name' | 'numGroups' | 'qualifiersPerGroup', string>>

export function validateTournamentForm(f: TournamentFormInput): FormErrors {
  const errors: FormErrors = {}
  if (!f.name.trim()) errors.name = 'El nombre es obligatorio'
  if (!Number.isInteger(f.numGroups) || f.numGroups < 1 || f.numGroups > 8) errors.numGroups = 'Entre 1 y 8 grupos'
  if (!Number.isInteger(f.qualifiersPerGroup) || f.qualifiersPerGroup < 1 || f.qualifiersPerGroup > 4) {
    errors.qualifiersPerGroup = 'Entre 1 y 4 clasificados por grupo'
  } else if (!errors.numGroups && (f.numGroups * f.qualifiersPerGroup) < 2) {
    // A bracket needs at least two qualifiers overall.
    errors.qualifiersPerGroup = 'Se necesitan al menos 2 clasificados en total'
  }
  return errors
}

export function toPayload(f: TournamentFormInput): NewTournament {
  const body: NewTournament = {
    name: f.name.trim(),
    numGroups: f.numGroups,
    qualifiersPerGroup: f.qualifiersPerGroup,
    groupLegs: f.groupLegs,
  }
  if (f.startsAt) body.startsAt = new Date(f.startsAt).toISOString()
  if (f.patchId !== null) body.patchId = f.patchId
  return body
}
