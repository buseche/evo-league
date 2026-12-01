import { describe, expect, it } from 'vitest'
import { lobbyTypeLabel, parseLobbyType, serializeLobbyType } from '@/utils/lobbyType'

describe('lobbyType utils', () => {
  it('parses open, noStats and restricted types', () => {
    expect(parseLobbyType('open')).toEqual({ kind: 'open', divisions: [] })
    expect(parseLobbyType('noStats')).toEqual({ kind: 'noStats', divisions: [] })
    expect(parseLobbyType('3A,A')).toEqual({ kind: 'restricted', divisions: ['A', '3A'] })
  })

  it('ignores unknown divisions and falls back to open when none remain', () => {
    expect(parseLobbyType('A,zz')).toEqual({ kind: 'restricted', divisions: ['A'] })
    expect(parseLobbyType('zz')).toEqual({ kind: 'open', divisions: [] })
  })

  it('serializes in canonical order A,3B,3A,2,1 without duplicates', () => {
    expect(serializeLobbyType('restricted', ['1', 'A', '2', 'A'])).toBe('A,2,1')
    expect(serializeLobbyType('restricted', ['3A', '3B'])).toBe('3B,3A')
    expect(serializeLobbyType('open', ['A'])).toBe('open')
    expect(serializeLobbyType('noStats')).toBe('noStats')
  })

  it('labels each kind in Spanish', () => {
    expect(lobbyTypeLabel('open')).toBe('Abierto')
    expect(lobbyTypeLabel('noStats')).toBe('Sin estadísticas')
    expect(lobbyTypeLabel('A,3B')).toBe('Restringido: A, 3B')
  })
})
