import { describe, expect, it } from 'vitest'
import { auditActionLabel } from '@/utils/permissions'

describe('auditActionLabel', () => {
  it('translates the tournament delete and reset actions', () => {
    expect(auditActionLabel('tournament.delete')).toBe('Torneo eliminado')
    expect(auditActionLabel('tournament.reset')).toBe('Torneo devuelto a borrador')
  })

  it('translates the emblem actions', () => {
    expect(auditActionLabel('patch.emblems_import')).toBe('Emblemas de parche importados')
    expect(auditActionLabel('patch.emblem_delete')).toBe('Emblema de parche quitado')
  })

  it('falls back to the raw key for unknown actions', () => {
    expect(auditActionLabel('x.y')).toBe('x.y')
  })
})
