import { describe, expect, it } from 'vitest'
import { formatDate, formatSigned, signedClass } from '@/utils/format'

describe('format utils', () => {
  it('formats an ISO date in es-ES', () => {
    const out = formatDate('2026-03-05T14:30:00Z')
    expect(out).toMatch(/2026/)
    expect(out).toMatch(/\b5\b|05/)
  })

  it('returns the raw value for an invalid date', () => {
    expect(formatDate('nope')).toBe('nope')
  })

  it('prefixes positive numbers with +', () => {
    expect(formatSigned(5)).toBe('+5')
    expect(formatSigned(-3)).toBe('-3')
    expect(formatSigned(0)).toBe('0')
  })

  it('maps sign to a text color class', () => {
    expect(signedClass(2)).toBe('text-success')
    expect(signedClass(-2)).toBe('text-danger')
    expect(signedClass(0)).toBe('text-muted')
  })
})
