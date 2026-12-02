import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import TournamentDetailView from '@/views/TournamentDetailView.vue'
import TournamentListView from '@/views/TournamentListView.vue'
import type { TournamentDetail } from '@/api/types'
import { detailFixture, jsonResponse, standing, tMatch, tie } from './fixtures'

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

describe('TournamentDetailView formats', () => {
  const ko = (id: number, over = {}) => tMatch(id, { stage: 'knockout', groupLabel: null, ...over })

  it('single-group tournaments title the table as a single standings table', async () => {
    const w = await mountAt(TournamentDetailView, '/tournaments/7', detailFixture())
    expect(w.find('[data-test="group"]').text()).toContain('Clasificación')
  })

  it('several groups keep one card per group', async () => {
    const d = detailFixture()
    d.tournament.numGroups = 2
    d.standings = { A: d.standings.A!, B: [standing(3, 1)] }
    const w = await mountAt(TournamentDetailView, '/tournaments/7', d)
    expect(w.findAll('[data-test="group"]').map((g) => g.text().slice(0, 7))).toEqual(['Grupo A', 'Grupo B'])
  })

  it('a league without final phase highlights only the leader and shows no knockout or final league', async () => {
    const d = detailFixture({ ties: [], matches: [tMatch(1, { status: 'played', homeScore: 1, awayScore: 0 })] })
    d.tournament.finalFormat = 'none'
    d.tournament.status = 'finished'
    const w = await mountAt(TournamentDetailView, '/tournaments/7', d)
    expect(w.findAll('.qualified')).toHaveLength(1)
    expect(w.find('[data-test="knockout"]').exists()).toBe(false)
    expect(w.find('[data-test="final-league"]').exists()).toBe(false)
  })

  it('renders the final league card with its table and fixtures', async () => {
    const d = detailFixture({
      ties: [],
      matches: [tMatch(5, { stage: 'final_league', groupLabel: null, status: 'played', homeScore: 3, awayScore: 1 })],
      finalStandings: [standing(1, 1), standing(2, 2, { points: 0 })],
    })
    d.tournament.finalFormat = 'league'
    d.tournament.status = 'final_league'
    const w = await mountAt(TournamentDetailView, '/tournaments/7', d)
    const card = w.find('[data-test="final-league"]')
    expect(card.exists()).toBe(true)
    expect(card.findAll('[data-test="standing-row"]')).toHaveLength(2)
    expect(card.findAll('[data-test="fixture"]')).toHaveLength(1)
  })

  it('shows aggregates and legs of two-legged ties in the bracket', async () => {
    const legs = [
      ko(10, { leg: 1, homeEntryId: 1, awayEntryId: 2, homeScore: 1, awayScore: 1, status: 'played' }),
      ko(11, { leg: 2, homeEntryId: 2, awayEntryId: 1, homeScore: 0, awayScore: 0, status: 'played', winnerEntryId: 1 }),
    ]
    const d = detailFixture({ matches: legs, ties: [tie(legs)] })
    const w = await mountAt(TournamentDetailView, '/tournaments/7', d)
    const card = w.find('[data-test="knockout"]')
    expect(card.findAll('[data-test="tie-leg"]')).toHaveLength(2)
    expect(card.find('[data-test="tie-penalties"]').exists()).toBe(true)
  })

  it('renders third place in its own card, outside the bracket', async () => {
    const third = ko(20, { stage: 'third_place', round: 2, homeEntryId: 2, awayEntryId: 4, homeScore: 2, awayScore: 1, winnerEntryId: 2, status: 'played' })
    const d = detailFixture({ thirdPlace: tie([third]) })
    const w = await mountAt(TournamentDetailView, '/tournaments/7', d)
    const card = w.find('[data-test="third-place"]')
    expect(card.text()).toContain('Tercer puesto')
    expect(card.find('.winner').text()).toContain('P2')
    expect(w.find('[data-test="knockout"]').find('[data-test="third-place"]').exists()).toBe(false)
  })

  it('shows the podium card only when a podium exists', async () => {
    let w = await mountAt(TournamentDetailView, '/tournaments/7', detailFixture())
    expect(w.find('[data-test="podium"]').exists()).toBe(false)
    w = await mountAt(TournamentDetailView, '/tournaments/7', detailFixture({ champion: 1, podium: { first: 1, second: 2, third: 3 } }))
    expect(w.find('[data-test="podium"]').text()).toContain('P3')
    expect(w.find('[data-test="champion"]').text()).toContain('P1')
  })
})

describe('TournamentDetailView player links', () => {
  const ko = (id: number, over = {}) => tMatch(id, { stage: 'knockout', groupLabel: null, ...over })
  const hrefs = (w: Awaited<ReturnType<typeof mountAt>>, sel: string) => w.findAll(sel).map((a) => a.attributes().href)

  it('links ties, third place, podium and champion to /players/:id', async () => {
    const third = ko(20, { stage: 'third_place', round: 2, homeEntryId: 3, awayEntryId: 4, homeScore: 2, awayScore: 1, winnerEntryId: 3, status: 'played' })
    const d = detailFixture({ champion: 1, podium: { first: 1, second: 2, third: 3 }, thirdPlace: tie([third]) })
    const w = await mountAt(TournamentDetailView, '/tournaments/7', d)
    expect(hrefs(w, '[data-test="champion"] [data-test="player-link"]')).toEqual(['/players/101'])
    expect(hrefs(w, '[data-test="podium"] [data-test="player-link"]')).toEqual(['/players/101', '/players/102', '/players/103'])
    expect(hrefs(w, '[data-test="third-place"] [data-test="player-link"]')).toEqual(['/players/103', '/players/104'])
    expect(w.find('[data-test="knockout"] [data-test="player-link"]').exists()).toBe(true)
  })

  it('links the final league table and fixtures', async () => {
    const d = detailFixture({
      ties: [],
      matches: [tMatch(5, { stage: 'final_league', groupLabel: null, status: 'played', homeScore: 3, awayScore: 1 })],
      finalStandings: [standing(1, 1), standing(2, 2, { points: 0 })],
    })
    d.tournament.finalFormat = 'league'
    d.tournament.status = 'final_league'
    const w = await mountAt(TournamentDetailView, '/tournaments/7', d)
    const card = w.find('[data-test="final-league"]')
    expect(card.findAll('[data-test="standing-row"] [data-test="player-link"]')).toHaveLength(2)
    expect(card.findAll('[data-test="fixture"] [data-test="player-link"]')).toHaveLength(2)
  })

  it('keeps plain text when an entry has no known player id', async () => {
    const d = detailFixture({ champion: 99, podium: { first: 99, second: null, third: null } })
    const w = await mountAt(TournamentDetailView, '/tournaments/7', d)
    expect(w.find('[data-test="champion"] [data-test="player-link"]').exists()).toBe(false)
    expect(w.find('[data-test="podium"] [data-test="player-link"]').exists()).toBe(false)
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

  describe('knockout-only tournaments', () => {
    const koOnly = (over: Partial<TournamentDetail> = {}) => {
      const d = detailFixture({ standings: {}, ...over })
      d.tournament.groupStage = false
      d.entries = d.entries.map((e) => ({ ...e, groupLabel: null }))
      return d
    }

    it('renders the bracket without group cards or empty tables', async () => {
      const w = await mountAt(TournamentDetailView, '/tournaments/7', koOnly())
      expect(w.find('[data-test="group"]').exists()).toBe(false)
      expect(w.text()).not.toContain('Grupo')
      expect(w.find('[data-test="knockout"]').exists()).toBe(true)
      expect(w.find('[data-test="standing-row"]').exists()).toBe(false)
    })

    it('shows third place, podium and a champion linked to the player', async () => {
      const third = tMatch(20, { stage: 'third_place', groupLabel: null, homeEntryId: 2, awayEntryId: 4, homeScore: 2, awayScore: 1, winnerEntryId: 2, status: 'played' })
      const d = koOnly({ champion: 1, thirdPlace: tie([third]), podium: { first: 1, second: 3, third: 2 } })
      d.tournament.status = 'finished'
      const w = await mountAt(TournamentDetailView, '/tournaments/7', d)
      expect(w.find('[data-test="third-place"]').exists()).toBe(true)
      expect(w.find('[data-test="podium"]').exists()).toBe(true)
      expect(w.find('[data-test="champion"] a').attributes('href')).toContain('101')
    })

    it('draft shows only the pending-draw message', async () => {
      const d = koOnly({ ties: [], matches: [] })
      d.tournament.status = 'draft'
      const w = await mountAt(TournamentDetailView, '/tournaments/7', d)
      expect(w.text()).toContain('El sorteo aún no se ha realizado.')
      expect(w.find('[data-test="group"]').exists()).toBe(false)
    })
  })
})

describe('TournamentListView', () => {
  it('lists knockout-only tournaments with a format tag and the standard status badge', async () => {
    const t = { ...detailFixture().tournament, groupStage: false, status: 'knockout' as const }
    const w = await mountAt(TournamentListView, '/tournaments', [t, { ...t, id: 8, groupStage: true }])
    const rows = w.findAll('[data-test="tournament-row"]')
    expect(rows).toHaveLength(2)
    expect(rows[0]!.find('[data-test="format-tag"]').text()).toBe('Eliminatorias directas')
    expect(rows[1]!.find('[data-test="format-tag"]').exists()).toBe(false)
    expect(rows[0]!.find('[data-test="status-badge"]').text()).toBe('Eliminatoria')
  })
})
