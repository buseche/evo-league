import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import EmblemImportModal from '@/components/EmblemImportModal.vue'
import { jsonResponse } from './fixtures'
import type { EmblemProposal } from '@/api/types'

const cand = (n: string, score: number) => ({ name: n, sourcePageUrl: `https://football-logos.cc/es/${n}/`, previewUrl: `https://assets.football-logos.cc/${n}.png`, score })
const proposals: EmblemProposal[] = [
  { teamIndex: 0, name: 'Real Madrid CF', abbr: 'RMA', kind: 'club', candidates: [cand('real-madrid', 1), cand('real-madrid-castilla', 0.7)] },
  { teamIndex: 1, name: 'Boca', abbr: 'BOC', kind: 'club', candidates: [cand('boca', 0.65)] },
  { teamIndex: 2, name: 'Zzyzx', abbr: 'ZZX', kind: 'club', candidates: [] },
]

function setup(responses: (() => Response)[]) {
  const f = vi.fn()
  for (const r of responses) f.mockImplementationOnce(async () => r())
  vi.stubGlobal('fetch', f)
  const pinia = createPinia()
  setActivePinia(pinia)
  return { f, mountIt: () => mount(EmblemImportModal, { props: { patchId: 3 }, global: { plugins: [pinia] } }) }
}

beforeEach(() => vi.unstubAllGlobals())

describe('EmblemImportModal review', () => {
  it('loads proposals and shows previews, scores, licence note and attribution', async () => {
    const { f, mountIt } = setup([() => jsonResponse(proposals)])
    const w = mountIt()
    await flushPromises()
    expect(f.mock.calls[0]?.[0]).toBe('/api/admin/patches/3/emblems/proposals')
    const rows = w.findAll('[data-test="review-row"]')
    expect(rows).toHaveLength(2)
    expect(rows[0]?.text()).toContain('Real Madrid CF')
    expect(rows[0]?.text()).toContain('100%')
    expect(rows[0]?.find('img').attributes('src')).toBe('https://assets.football-logos.cc/real-madrid.png')
    expect((rows[0]?.find('[data-test="include"]').element as HTMLInputElement).checked).toBe(true)
    expect((rows[1]?.find('[data-test="include"]').element as HTMLInputElement).checked).toBe(false)
    expect(w.find('[data-test="no-candidates"]').text()).toContain('1 equipo')
    expect(w.text()).toContain('Emblemas: football-logos.cc')
    expect(w.find('[data-test="licence-note"]').text()).toMatch(/no comercial/i)
    expect(w.find('[data-test="licence-note"]').text()).toMatch(/cr[eé]dito/i)
    expect(w.find('[data-test="source-link"]').attributes('href')).toBe('https://football-logos.cc')
  })

  it('shows the load error with retry', async () => {
    const problem = () => jsonResponse({ type: 'about:blank', title: 'Bad Gateway', status: 502, detail: 'the emblem source is not available right now' }, 502)
    const { f, mountIt } = setup([problem, () => jsonResponse(proposals)])
    const w = mountIt()
    await flushPromises()
    expect(w.find('[data-test="load-error"]').text()).toContain('not available')
    await w.find('[data-test="retry"]').trigger('click')
    await flushPromises()
    expect(f).toHaveBeenCalledTimes(2)
    expect(w.findAll('[data-test="review-row"]')).toHaveLength(2)
  })

  it('confirm sends the picked candidate, skips unchecked rows, and shows the summary', async () => {
    const summary = { stored: 1, failed: 1, results: [{ teamIndex: 0, stored: true, reason: null }, { teamIndex: 1, stored: false, reason: 'not_png' }] }
    const { f, mountIt } = setup([() => jsonResponse(proposals), () => jsonResponse(summary), () => jsonResponse([])])
    const w = mountIt()
    await flushPromises()
    const rows = w.findAll('[data-test="review-row"]')
    await rows[0]?.find('[data-test="candidate"]').setValue('1')
    await rows[1]?.find('[data-test="include"]').setValue(true)
    expect(w.find('[data-test="confirm"]').text()).toContain('2')
    await w.find('[data-test="confirm"]').trigger('click')
    await flushPromises()
    const put = f.mock.calls[1]!
    expect(put[0]).toBe('/api/admin/patches/3/emblems')
    expect(put[1].method).toBe('PUT')
    expect(JSON.parse(put[1].body).items).toEqual([
      { teamIndex: 0, sourcePageUrl: 'https://football-logos.cc/es/real-madrid-castilla/' },
      { teamIndex: 1, sourcePageUrl: 'https://football-logos.cc/es/boca/' },
    ])
    const result = w.find('[data-test="result"]')
    expect(result.text()).toContain('1 guardado')
    expect(result.text()).toContain('1 con error')
    expect(result.text()).toContain('Boca')
    expect(result.text()).toContain('PNG')
  })

  it('splits large selections into chunks of 25', async () => {
    const many: EmblemProposal[] = Array.from({ length: 30 }, (_, i) => ({ teamIndex: i, name: `T${i}`, abbr: 'T', kind: 'club', candidates: [cand(`t${i}`, 1)] }))
    const ok = (n: number) => () => jsonResponse({ stored: n, failed: 0, results: Array.from({ length: n }, (_, i) => ({ teamIndex: i, stored: true, reason: null })) })
    const { f, mountIt } = setup([() => jsonResponse(many), ok(25), ok(5), () => jsonResponse([])])
    const w = mountIt()
    await flushPromises()
    await w.find('[data-test="confirm"]').trigger('click')
    await flushPromises()
    expect(JSON.parse(f.mock.calls[1]![1].body).items).toHaveLength(25)
    expect(JSON.parse(f.mock.calls[2]![1].body).items).toHaveLength(5)
    expect(w.find('[data-test="result"]').text()).toContain('30 guardados')
  })

  it('disables confirm with nothing selected and emits close', async () => {
    const { mountIt } = setup([() => jsonResponse([proposals[1]])])
    const w = mountIt()
    await flushPromises()
    expect(w.find('[data-test="confirm"]').attributes('disabled')).toBeDefined()
    await w.find('[data-test="close"]').trigger('click')
    expect(w.emitted('close')).toBeTruthy()
  })
})
