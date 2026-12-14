import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import Emblem from '@/components/Emblem.vue'
import { chunk, emblemUrl, initialSelection, reasonLabel, selectedItems } from '@/utils/emblem'
import type { EmblemProposal } from '@/api/types'

describe('Emblem', () => {
  it('renders an img with alt, fixed size and the versioned URL', () => {
    const w = mount(Emblem, { props: { patchId: 4, teamIndex: 7, version: 'abc123', name: 'Boca', size: 24 } })
    const img = w.find('img')
    expect(img.attributes('src')).toBe('/api/patches/4/teams/7/emblem?v=abc123')
    expect(img.attributes('alt')).toBe('Escudo de Boca')
    expect(img.attributes('width')).toBe('24')
    expect(img.attributes('height')).toBe('24')
    expect(img.attributes('loading')).toBe('lazy')
  })

  it('shows a same-size placeholder when the team has no emblem', () => {
    const w = mount(Emblem, { props: { patchId: 4, teamIndex: 7, version: null, name: 'Boca' } })
    expect(w.find('img').exists()).toBe(false)
    const ph = w.find('[data-test="emblem-fallback"]')
    expect(ph.exists()).toBe(true)
    expect(ph.attributes('style')).toContain('width: 20px')
  })

  it('falls back to the placeholder when the image fails to load', async () => {
    const w = mount(Emblem, { props: { patchId: 4, teamIndex: 7, version: 'v', name: 'Boca' } })
    await w.find('img').trigger('error')
    expect(w.find('img').exists()).toBe(false)
    expect(w.find('[data-test="emblem-fallback"]').exists()).toBe(true)
  })

  it('accepts an explicit src for review previews', () => {
    const w = mount(Emblem, { props: { src: 'https://assets.football-logos.cc/x.png', name: 'Boca' } })
    expect(w.find('img').attributes('src')).toBe('https://assets.football-logos.cc/x.png')
    expect(w.find('img').attributes('referrerpolicy')).toBe('no-referrer')
  })
})

const proposal = (i: number, scores: number[]): EmblemProposal => ({
  teamIndex: i, name: `T${i}`, abbr: 'T', kind: 'club',
  candidates: scores.map((s, n) => ({ name: `C${i}${n}`, sourcePageUrl: `https://football-logos.cc/x/c${i}${n}/`, previewUrl: 'https://assets.football-logos.cc/p.png', score: s })),
})

describe('emblem utils', () => {
  it('builds the versioned URL', () => {
    expect(emblemUrl({ patchId: 1, teamIndex: 2, version: 'a b' })).toBe('/api/patches/1/teams/2/emblem?v=a%20b')
  })

  it('pre-selects only confident matches and skips teams without candidates', () => {
    const ps = [proposal(0, [1]), proposal(1, [0.7]), proposal(2, [])]
    const sel = initialSelection(ps)
    expect(sel[0]?.include).toBe(true)
    expect(sel[1]?.include).toBe(false)
    expect(sel[2]?.include).toBe(false)
  })

  it('selectedItems uses the chosen candidate and ignores unchecked or empty rows', () => {
    const ps = [proposal(0, [1, 0.8]), proposal(1, [0.9]), proposal(2, [])]
    const sel = initialSelection(ps)
    sel[0] = { include: true, candidate: 1 }
    sel[2] = { include: true, candidate: 0 }
    expect(selectedItems(ps, sel)).toEqual([
      { teamIndex: 0, sourcePageUrl: 'https://football-logos.cc/x/c01/' },
      { teamIndex: 1, sourcePageUrl: 'https://football-logos.cc/x/c10/' },
    ])
  })

  it('chunks and labels reasons', () => {
    expect(chunk([1, 2, 3, 4, 5], 2)).toEqual([[1, 2], [3, 4], [5]])
    expect(reasonLabel('not_png')).toContain('PNG')
    expect(reasonLabel('weird')).toBe('Error desconocido')
    expect(reasonLabel(null)).toBe('')
  })
})
