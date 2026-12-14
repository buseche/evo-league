import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createMemoryHistory, createRouter } from 'vue-router'
import StandingsTable from '@/components/StandingsTable.vue'
import FixtureList from '@/components/FixtureList.vue'
import BracketView from '@/components/BracketView.vue'
import MatchRow from '@/components/MatchRow.vue'
import TournamentDetailView from '@/views/TournamentDetailView.vue'
import { entryPlayerIds } from '@/utils/tournament'
import { createPinia, setActivePinia } from 'pinia'
import { flushPromises } from '@vue/test-utils'
import { vi } from 'vitest'
import { detailFixture, jsonResponse, match, standing, tMatch, tie } from './fixtures'

const names = { 1: 'P1', 2: 'P2' }
const playerIds = { 1: 101, 2: 102 }
const router = () => createRouter({ history: createMemoryHistory(), routes: [{ path: '/:p(.*)*', component: { template: '<div />' } }] })
const hrefs = (w: ReturnType<typeof mount>) => w.findAll('a').map((a) => a.attributes('href'))

describe('entryPlayerIds', () => {
  it('maps entry ids to player ids', () => {
    expect(entryPlayerIds([{ id: 1, playerId: 101, playerName: 'a', groupLabel: null, seed: null, teamIndex: null, teamName: null, emblemVersion: null }])).toEqual({ 1: 101 })
  })
})

describe('player links', () => {
  it('StandingsTable links names to /players/:id when ids are known', () => {
    const rows = [standing(1, 1), standing(2, 2)]
    const w = mount(StandingsTable, { props: { rows, names, qualifiers: 1, playerIds }, global: { plugins: [router()] } })
    expect(hrefs(w)).toEqual(['/players/101', '/players/102'])
  })

  it('StandingsTable renders plain text without ids', () => {
    const w = mount(StandingsTable, { props: { rows: [standing(1, 1)], names, qualifiers: 1 } })
    expect(w.find('a').exists()).toBe(false)
    expect(w.text()).toContain('P1')
  })

  it('FixtureList links both sides and skips undefined slots', () => {
    const matches = [tMatch(1), tMatch(2, { awayEntryId: null })]
    const w = mount(FixtureList, { props: { matches, names, playerIds }, global: { plugins: [router()] } })
    expect(hrefs(w)).toEqual(['/players/101', '/players/102', '/players/101'])
    expect(w.text()).toContain('Por definir')
  })

  it('BracketView links both sides', () => {
    const ties = [tie([tMatch(1, { stage: 'knockout' })])]
    const w = mount(BracketView, { props: { ties, names, playerIds }, global: { plugins: [router()] } })
    expect(hrefs(w)).toEqual(['/players/101', '/players/102'])
  })

  it('MatchRow has only names (no ids in the match data), so it never links', () => {
    const w = mount(MatchRow, { props: { match: match(1) }, global: { plugins: [router()] } })
    expect(w.find('a').exists()).toBe(false)
  })

  it('TournamentDetailView wires entry player ids into its tables', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse(detailFixture())))
    const pinia = createPinia()
    setActivePinia(pinia)
    const r = createRouter({ history: createMemoryHistory(), routes: [{ path: '/tournaments/:id', component: TournamentDetailView }, { path: '/players/:id', component: { template: '<div />' } }] })
    await r.push('/tournaments/7')
    const w = mount(TournamentDetailView, { global: { plugins: [pinia, r] } })
    await flushPromises()
    expect(hrefs(w)).toContain('/players/101')
    vi.unstubAllGlobals()
  })
})
