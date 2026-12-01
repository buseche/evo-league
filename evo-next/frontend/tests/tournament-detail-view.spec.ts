import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import TournamentDetailView from '@/views/TournamentDetailView.vue'
import TournamentListView from '@/views/TournamentListView.vue'
import { detailFixture, jsonResponse } from './fixtures'

async function mountAt(component: object, path: string, data: unknown) {
  vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse(data)))
  const pinia = createPinia()
  setActivePinia(pinia)
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/tournaments/:id', component }, { path: '/tournaments', component }],
  })
  await router.push(path)
  const w = mount(component, { global: { plugins: [pinia, router] } })
  await flushPromises()
  return w
}

beforeEach(() => vi.unstubAllGlobals())

describe('TournamentDetailView', () => {
  it('renders groups, standings highlight, fixtures and bracket', async () => {
    const w = await mountAt(TournamentDetailView, '/tournaments/7', detailFixture())
    expect(w.find('[data-test="title"]').text()).toBe('Copa Evo')
    expect(w.findAll('[data-test="group"]')).toHaveLength(1)
    expect(w.findAll('.qualified')).toHaveLength(2)
    expect(w.findAll('[data-test="fixture"]')).toHaveLength(2)
    expect(w.find('[data-test="fixture-score"]').text()).toBe('2 - 1')
    expect(w.findAll('[data-test="bracket-round"]')).toHaveLength(2)
    expect(w.find('[data-test="champion"]').exists()).toBe(false)
  })

  it('shows team names next to players when present, and nothing otherwise', async () => {
    const d = detailFixture()
    d.entries[0] = { ...d.entries[0]!, teamIndex: 0, teamName: 'BRA' }
    let w = await mountAt(TournamentDetailView, '/tournaments/7', d)
    const labels = w.findAll('[data-test="team-name"]').map((n) => n.text())
    expect(labels.length).toBeGreaterThanOrEqual(3)
    expect(new Set(labels)).toEqual(new Set(['(BRA)']))
    w = await mountAt(TournamentDetailView, '/tournaments/7', detailFixture())
    expect(w.find('[data-test="team-name"]').exists()).toBe(false)
  })

  it('shows the champion banner', async () => {
    const w = await mountAt(TournamentDetailView, '/tournaments/7', detailFixture({ champion: 1 }))
    expect(w.find('[data-test="champion"]').text()).toContain('P1')
  })
})

describe('TournamentListView', () => {
  it('lists tournaments with status and link', async () => {
    const w = await mountAt(TournamentListView, '/tournaments', [detailFixture().tournament])
    const row = w.find('[data-test="tournament-row"]')
    expect(row.text()).toContain('Copa Evo')
    expect(row.find('a').attributes('href')).toBe('/tournaments/7')
    expect(row.find('[data-test="status-badge"]').text()).toBe('Eliminatoria')
  })
})
