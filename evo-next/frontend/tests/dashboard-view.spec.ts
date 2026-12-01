import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import DashboardView from '@/views/DashboardView.vue'
import { jsonResponse, match } from './fixtures'

const profiles = [{ id: 1, name: 'ike', rating: 1500, points: 10, rank: 3, disconnects: 0, secondsPlayed: 60 }]
const summary = { played: 14, won: 8, drawn: 2, lost: 4, goalsFor: 20, goalsAgainst: 11 }

function mockApi(matches = [match(2), match(1)]) {
  const f = vi.fn().mockImplementation((url: string) => {
    if (url.includes('/profiles')) return Promise.resolve(jsonResponse(profiles))
    if (url.includes('/summary')) return Promise.resolve(jsonResponse(summary))
    return Promise.resolve(jsonResponse({ items: matches, nextCursor: null }))
  })
  vi.stubGlobal('fetch', f)
  return f
}

function mountView() {
  const pinia = createPinia()
  setActivePinia(pinia)
  return mount(DashboardView, { global: { plugins: [pinia] } })
}

beforeEach(() => vi.unstubAllGlobals())

describe('DashboardView', () => {
  it('renders summary numbers and goal difference', async () => {
    mockApi()
    const w = mountView()
    await flushPromises()
    const boxes = w.findAll('[data-test="stat"]').map((b) => b.text())
    expect(boxes.some((t) => t.includes('14'))).toBe(true)
    expect(boxes.some((t) => t.includes('8'))).toBe(true)
    expect(w.find('[data-test="goal-diff"]').text()).toContain('+9')
  })

  it('renders profiles and requests the last 5 matches', async () => {
    const f = mockApi()
    const w = mountView()
    await flushPromises()
    expect(w.find('[data-test="profiles"]').text()).toContain('ike')
    expect(w.find('[data-test="profiles"]').text()).toContain('1500')
    expect(f.mock.calls.some((c) => c[0] === '/api/me/matches?limit=5')).toBe(true)
    expect(w.findAll('[data-test="match-row"]')).toHaveLength(2)
  })

  it('shows empty states without data', async () => {
    mockApi([])
    const w = mountView()
    await flushPromises()
    expect(w.text()).toContain('Todavía no hay partidos registrados.')
  })
})
