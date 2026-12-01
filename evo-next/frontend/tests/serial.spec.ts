import { describe, expect, it } from 'vitest'
import { isValidSerial, normalizeSerial } from '@/utils/serial'

describe('serial', () => {
  it('strips dashes and whitespace and uppercases', () => {
    expect(normalizeSerial(' abcd-1234-efgh-5678-ijkl ')).toBe('ABCD1234EFGH5678IJKL')
  })
  it('accepts exactly 20 alphanumerics', () => {
    expect(isValidSerial('ABCD-1234-EFGH-5678-IJKL')).toBe(true)
  })
  it('rejects wrong length or symbols', () => {
    expect(isValidSerial('ABCD-1234')).toBe(false)
    expect(isValidSerial('ABCD-1234-EFGH-5678-IJK!')).toBe(false)
    expect(isValidSerial('')).toBe(false)
  })
})
