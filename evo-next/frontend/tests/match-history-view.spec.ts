import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import MatchHistoryView from '@/views/MatchHistoryView.vue'
import { jsonResponse, match } from './fixtures'

function mountView() {
  const pinia = createPinia()
  setActivePinia(pinia)
  return mount(MatchHistoryView, { global: { plugins: [pinia] } })
}

beforeEach(() => vi.unstubAllGlobals())

describe('MatchHistoryView', () => {
  it('renders a row per match with teams, score and badge', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        jsonResponse({ items: [match(2), match(1, { result: 'L', ratingDiff: -8 })], nextCursor: null }),
      ),
    )
    const w = mountView()
    await flushPromises()
    expect(w.findAll('[data-test="match-row"]')).toHaveLength(2)
    expect(w.text()).toContain('Brasil')
    expect(w.text()).toContain('Chile')
    expect(w.text()).toContain('2 - 1')
    expect(w.text()).toContain('+12')
    expect(w.text()).toContain('-8')
    expect(w.find('.badge-danger').exists()).toBe(true)
  })

  it('shows Cargar mas only with a cursor and loads the next page', async () => {
    const f = vi
      .fn()
      .mockResolvedValueOnce(jsonResponse({ items: [match(2)], nextCursor: 2 }))
      .mockResolvedValueOnce(jsonResponse({ items: [match(1)], nextCursor: null }))
    vi.stubGlobal('fetch', f)
    const w = mountView()
    await flushPromises()
    const btn = w.find('[data-test="load-more"]')
    expect(btn.exists()).toBe(true)
    await btn.trigger('click')
    await flushPromises()
    expect(w.findAll('[data-test="match-row"]')).toHaveLength(2)
    expect(w.find('[data-test="load-more"]').exists()).toBe(false)
  })

  it('shows the empty state when there are no matches', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse({ items: [], nextCursor: null })))
    const w = mountView()
    await flushPromises()
    expect(w.text()).toContain('Todavía no hay partidos registrados.')
    expect(w.find('[data-test="load-more"]').exists()).toBe(false)
  })

  it('shows an inline error with retry', async () => {
    const f = vi
      .fn()
      .mockResolvedValueOnce(jsonResponse({ type: 'x', title: 'Boom', status: 500, detail: 'fallo' }, 500))
      .mockResolvedValueOnce(jsonResponse({ items: [match(1)], nextCursor: null }))
    vi.stubGlobal('fetch', f)
    const w = mountView()
    await flushPromises()
    expect(w.find('[data-test="error"]').text()).toContain('fallo')
    await w.find('[data-test="retry"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-test="error"]').exists()).toBe(false)
    expect(w.findAll('[data-test="match-row"]')).toHaveLength(1)
  })
})
