import { describe, expect, it } from 'vitest'
import { validateAvatar, validateProfileForm, type ProfileFormState } from '@/utils/profileForm'

const countries = ['Chile', 'Spain']
const form = (over: Partial<ProfileFormState> = {}): ProfileFormState => ({
  alias: '', message: '', nationality: '', country: '', favTeam1: null, favTeam2: null, ...over,
})

describe('validateProfileForm', () => {
  it('accepts an empty form and limits counted in characters', () => {
    expect(validateProfileForm(form(), countries)).toEqual({})
    expect(validateProfileForm(form({ alias: 'ñ'.repeat(20), message: 'ñ'.repeat(40) }), countries)).toEqual({})
  })

  it('rejects over-long alias and message after trimming', () => {
    const errors = validateProfileForm(form({ alias: 'x'.repeat(21), message: 'x'.repeat(41) }), countries)
    expect(errors.alias).toContain('20')
    expect(errors.message).toContain('40')
    expect(validateProfileForm(form({ alias: `  ${'x'.repeat(20)}  ` }), countries)).toEqual({})
  })

  it.each(['<', '>', '&', '"', "'", '`'])('rejects markup character %s', (c) => {
    expect(validateProfileForm(form({ alias: `a${c}b` }), countries).alias).toBeDefined()
    expect(validateProfileForm(form({ message: `a${c}b` }), countries).message).toBeDefined()
  })

  it('rejects emoji, invisible, bidi and control characters', () => {
    for (const bad of ['a\u{1F600}', 'a‮b', 'a​', '﻿a', 'a­', 'a\nb', 'a\u0085']) {
      expect(validateProfileForm(form({ alias: bad }), countries).alias, JSON.stringify(bad)).toBeDefined()
    }
    expect(validateProfileForm(form({ alias: 'José 中文' }), countries)).toEqual({})
  })

  it('requires nationality and country from the list, and distinct teams', () => {
    const errors = validateProfileForm(form({ nationality: 'Narnia', country: 'Mordor', favTeam1: 3, favTeam2: 3 }), countries)
    expect(Object.keys(errors).sort()).toEqual(['country', 'favTeams', 'nationality'])
    expect(validateProfileForm(form({ nationality: 'Spain', country: 'Chile', favTeam1: 3, favTeam2: 4 }), countries)).toEqual({})
  })
})

describe('validateAvatar', () => {
  it('accepts PNG, JPEG and GIF up to 512 KB', () => {
    for (const type of ['image/png', 'image/jpeg', 'image/gif']) expect(validateAvatar({ type, size: 512 * 1024 })).toBeNull()
  })

  it('rejects other types and oversize files', () => {
    expect(validateAvatar({ type: 'image/webp', size: 5 })).toContain('Formato')
    expect(validateAvatar({ type: 'image/svg+xml', size: 5 })).toContain('Formato')
    expect(validateAvatar({ type: 'image/png', size: 512 * 1024 + 1 })).toContain('512 KB')
  })
})
