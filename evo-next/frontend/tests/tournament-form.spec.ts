import { describe, expect, it } from 'vitest'
import { normalizeForm, toPayload, validateTournamentForm, type TournamentFormInput } from '@/utils/tournamentForm'

const base = (over: Partial<TournamentFormInput> = {}): TournamentFormInput => ({
  name: 'Copa', format: 'groups', numGroups: 2, qualifiersPerGroup: 2, groupLegs: 1,
  finalFormat: 'knockout', knockoutLegs: 1, finalLegs: 1, finalLeagueLegs: 1, thirdPlace: false,
  startsAt: '', patchId: null, ...over,
})

describe('validateTournamentForm', () => {
  it('accepts the default groups + knockout form', () => {
    expect(validateTournamentForm(base())).toEqual({})
  })

  it('requires a name and 2-8 groups in groups format', () => {
    expect(validateTournamentForm(base({ name: ' ', numGroups: 9 }))).toMatchObject({ name: expect.any(String), numGroups: expect.any(String) })
    expect(validateTournamentForm(base({ numGroups: 1 })).numGroups).toBeDefined()
  })

  it('league format ignores numGroups and allows no final phase', () => {
    expect(validateTournamentForm(base({ format: 'league', numGroups: 5, finalFormat: 'none', qualifiersPerGroup: 9 }))).toEqual({})
  })

  it('rejects no final phase with several groups', () => {
    expect(validateTournamentForm(base({ finalFormat: 'none' })).finalFormat).toBeDefined()
  })

  it('bounds qualifiers and requires at least 2 overall for a final phase', () => {
    expect(validateTournamentForm(base({ qualifiersPerGroup: 5 })).qualifiersPerGroup).toBeDefined()
    expect(validateTournamentForm(base({ format: 'league', qualifiersPerGroup: 1 })).qualifiersPerGroup).toBeDefined()
    expect(validateTournamentForm(base({ format: 'league', qualifiersPerGroup: 2 }))).toEqual({})
  })

  it('third place needs a knockout with at least 4 qualifiers', () => {
    expect(validateTournamentForm(base({ thirdPlace: true, qualifiersPerGroup: 1 })).thirdPlace).toBeDefined()
    expect(validateTournamentForm(base({ thirdPlace: true })).thirdPlace).toBeUndefined()
    expect(validateTournamentForm(base({ format: 'league', thirdPlace: true, qualifiersPerGroup: 4 })).thirdPlace).toBeUndefined()
    expect(validateTournamentForm(base({ format: 'league', thirdPlace: true, qualifiersPerGroup: 3 })).thirdPlace).toBeDefined()
    // Stale checkbox under another final format is ignored, like the backend does.
    expect(validateTournamentForm(base({ finalFormat: 'league', thirdPlace: true, qualifiersPerGroup: 1 })).thirdPlace).toBeUndefined()
  })
})

describe('knockout-only format', () => {
  const ko = (over: Partial<TournamentFormInput> = {}) => base({ format: 'knockout', ...over })

  it('needs only a name, ignoring group and qualifier fields', () => {
    expect(validateTournamentForm(ko({ numGroups: 99, qualifiersPerGroup: 99, finalFormat: 'none' }))).toEqual({})
    expect(validateTournamentForm(ko({ name: ' ' })).name).toBeDefined()
  })

  it('does not block third place in the form (checked at draw time)', () => {
    expect(validateTournamentForm(ko({ thirdPlace: true }))).toEqual({})
  })

  it('normalizeForm pins the knockout final format', () => {
    expect(normalizeForm(ko({ finalFormat: 'none' })).finalFormat).toBe('knockout')
    expect(normalizeForm(ko({ finalFormat: 'league' })).finalFormat).toBe('knockout')
  })

  it('payload sends groupStage false and no group or league fields', () => {
    expect(toPayload(ko({ knockoutLegs: 2, finalLegs: 2, thirdPlace: true, groupLegs: 2, finalLeagueLegs: 2 }))).toEqual({
      name: 'Copa', groupStage: false, finalFormat: 'knockout', knockoutLegs: 2, finalLegs: 2, thirdPlace: true,
    })
  })

  it('existing formats never send groupStage', () => {
    expect('groupStage' in toPayload(base())).toBe(false)
  })
})

describe('normalizeForm', () => {
  it('moves groups back to a final phase when none is selected', () => {
    expect(normalizeForm(base({ finalFormat: 'none' })).finalFormat).toBe('knockout')
  })

  it('league format pins one group', () => {
    expect(normalizeForm(base({ format: 'league' })).numGroups).toBe(1)
  })

  it('switching to groups from a one-group value restores 2 groups', () => {
    expect(normalizeForm(base({ numGroups: 1 })).numGroups).toBe(2)
  })
})

describe('toPayload', () => {
  it('sends only the fields relevant to knockout', () => {
    expect(toPayload(base({ knockoutLegs: 2, finalLegs: 2, thirdPlace: true, finalLeagueLegs: 2 }))).toEqual({
      name: 'Copa', numGroups: 2, qualifiersPerGroup: 2, groupLegs: 1,
      finalFormat: 'knockout', knockoutLegs: 2, finalLegs: 2, thirdPlace: true,
    })
  })

  it('sends final league legs only for a final league', () => {
    expect(toPayload(base({ finalFormat: 'league', finalLeagueLegs: 2, thirdPlace: true }))).toEqual({
      name: 'Copa', numGroups: 2, qualifiersPerGroup: 2, groupLegs: 1, finalFormat: 'league', finalLeagueLegs: 2,
    })
  })

  it('league with no final phase sends one group and one qualifier', () => {
    expect(toPayload(base({ format: 'league', finalFormat: 'none', groupLegs: 2, numGroups: 4, qualifiersPerGroup: 3 }))).toEqual({
      name: 'Copa', numGroups: 1, qualifiersPerGroup: 1, groupLegs: 2, finalFormat: 'none',
    })
  })

  it('adds optional start date and patch', () => {
    const p = toPayload(base({ startsAt: '2026-03-05T10:00', patchId: 4 }))
    expect(p.patchId).toBe(4)
    expect(p.startsAt).toMatch(/^2026-03-05T/)
  })
})
