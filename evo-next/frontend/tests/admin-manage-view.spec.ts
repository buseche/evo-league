import { beforeEach, describe, expect, it, vi } from 'vitest'
import { notify, resetNotify } from './notifyMock'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import AdminTournamentManageView from '@/views/AdminTournamentManageView.vue'
import { detailFixture, jsonResponse, standing, tMatch, tie } from './fixtures'
import type { TournamentDetail } from '@/api/types'

vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())

const teams = [
  { index: 0, name: 'Brasil', abbr: 'BRA', kind: 'national', renamed: false },
  { index: 1, name: 'Chile', abbr: 'CHI', kind: 'national', renamed: false },
  { index: 2, name: 'Boca', abbr: 'BOC', kind: 'club', renamed: false },
]

async function mountWith(detail: TournamentDetail, fetchMock?: ReturnType<typeof vi.fn>) {
  vi.stubGlobal('fetch', fetchMock ?? vi.fn().mockResolvedValue(jsonResponse(detail)))
  const pinia = createPinia()
  setActivePinia(pinia)
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/admin/tournaments/:id', component: AdminTournamentManageView }] })
  await router.push('/admin/tournaments/7')
  const w = mount(AdminTournamentManageView, { global: { plugins: [pinia, router] } })
  await flushPromises()
  return w
}

beforeEach(() => {
  vi.unstubAllGlobals()
  resetNotify()
})

describe('AdminTournamentManageView', () => {
  it('draft: draw buttons stay disabled until 2*numGroups players', async () => {
    const d = detailFixture()
    d.tournament.status = 'draft'
    d.tournament.numGroups = 2
    d.entries = d.entries.slice(0, 3)
    const w = await mountWith(d)
    expect(w.find('[data-test="panel-draft"]').exists()).toBe(true)
    expect(w.find('[data-test="counter"]').text()).toBe('3')
    expect(w.find('[data-test="draw-random"]').attributes('disabled')).toBeDefined()
    expect(w.find('[data-test="draw-seeded"]').attributes('disabled')).toBeDefined()
  })

  it('draft: draw enabled with enough players', async () => {
    const d = detailFixture()
    d.tournament.status = 'draft'
    d.tournament.numGroups = 2
    const w = await mountWith(d)
    expect(w.find('[data-test="draw-random"]').attributes('disabled')).toBeUndefined()
  })

  it('groups: knockout button enabled only when every group match is played', async () => {
    const d = detailFixture()
    d.tournament.status = 'groups'
    d.matches = [tMatch(1, { status: 'played', homeScore: 1, awayScore: 0 }), tMatch(2)]
    let w = await mountWith(d)
    expect(w.find('[data-test="advance"]').attributes('disabled')).toBeDefined()
    d.matches = [tMatch(1, { status: 'played', homeScore: 1, awayScore: 0 }), tMatch(2, { status: 'played', homeScore: 0, awayScore: 0 })]
    w = await mountWith(d)
    expect(w.find('[data-test="advance"]').attributes('disabled')).toBeUndefined()
  })

  it('labels the advance button and never offers it for a league without a final phase', async () => {
    const played = [tMatch(1, { status: 'played', homeScore: 1, awayScore: 0 })]
    const button = async (finalFormat: 'knockout' | 'league' | 'none') => {
      const d = detailFixture({ matches: played })
      d.tournament.status = 'groups'
      d.tournament.finalFormat = finalFormat
      const w = await mountWith(d)
      return w.find('[data-test="advance"]')
    }
    expect((await button('knockout')).text()).toBe('Pasar a fase final')
    expect((await button('league')).text()).toBe('Pasar a fase final')
    expect((await button('none')).exists()).toBe(false)
  })

  it('finished league without final phase keeps group editors so results can be corrected', async () => {
    const d = detailFixture({
      matches: [tMatch(1, { status: 'played', homeScore: 1, awayScore: 0 }), tMatch(2, { status: 'played', homeScore: 0, awayScore: 0, homeEntryId: 3, awayEntryId: 4 })],
      ties: [],
      champion: 1,
    })
    d.tournament.status = 'finished'
    d.tournament.finalFormat = 'none'
    d.tournament.numGroups = 1
    const f = vi.fn().mockResolvedValue(jsonResponse(d))
    const w = await mountWith(d, f)
    expect(w.findAll('[data-test="panel-groups"] [data-test="score-editor"]')).toHaveLength(2)
    expect(w.find('[data-test="advance"]').exists()).toBe(false)
    const first = w.find('[data-test="score-editor"]')
    await first.find('[data-test="home-score"]').setValue('3')
    await first.trigger('submit')
    await flushPromises()
    expect(f.mock.calls.some((c) => c[0] === '/api/admin/tournaments/7/matches/1' && c[1]?.method === 'PUT')).toBe(true)
  })

  it('finished with a final phase: group results are read-only', async () => {
    const d = detailFixture({ matches: [tMatch(1, { status: 'played', homeScore: 1, awayScore: 0 })], ties: [] })
    d.tournament.status = 'finished'
    d.tournament.finalFormat = 'knockout'
    const w = await mountWith(d)
    expect(w.find('[data-test="score-editor"]').exists()).toBe(false)
  })

  it('finished final league and knockout stay editable', async () => {
    const fl = detailFixture({ matches: [tMatch(5, { stage: 'final_league', groupLabel: null, status: 'played', homeScore: 1, awayScore: 0 })], ties: [] })
    fl.tournament.status = 'finished'
    fl.tournament.finalFormat = 'league'
    let w = await mountWith(fl)
    expect(w.findAll('[data-test="panel-final-league"] [data-test="score-editor"]')).toHaveLength(1)
    const m = tMatch(3, { stage: 'knockout', groupLabel: null, homeScore: 1, awayScore: 0, status: 'played', winnerEntryId: 1 })
    const ko = detailFixture({ matches: [m], ties: [tie([m])], thirdPlace: tie([tMatch(4, { stage: 'third_place', groupLabel: null, homeEntryId: 3, awayEntryId: 4 })]) })
    ko.tournament.status = 'finished'
    w = await mountWith(ko)
    expect(w.findAll('[data-test="panel-knockout"] [data-test="score-editor"]')).toHaveLength(2)
  })

  it('surfaces the backend refusal when a correction is rejected', async () => {
    const m = tMatch(3, { stage: 'knockout', groupLabel: null, homeScore: 1, awayScore: 0, status: 'played', winnerEntryId: 1 })
    const d = detailFixture({ matches: [m], ties: [tie([m])] })
    d.tournament.status = 'finished'
    const f = vi.fn().mockImplementation((_u: string, init?: RequestInit) =>
      Promise.resolve(init?.method === 'PUT' ? jsonResponse({ detail: 'the next match is already decided' }, 409) : jsonResponse(d)))
    const w = await mountWith(d, f)
    await w.find('[data-test="score-editor"]').trigger('submit')
    await flushPromises()
    expect(w.find('[data-test="error"]').exists()).toBe(true)
  })

  it('posts to /advance and toasts per format', async () => {
    const played = [tMatch(1, { status: 'played', homeScore: 1, awayScore: 0 })]
    const run = async (finalFormat: 'league' | 'knockout') => {
      const d = detailFixture({ matches: played })
      d.tournament.status = 'groups'
      d.tournament.finalFormat = finalFormat
      const f = vi.fn().mockResolvedValue(jsonResponse(d))
      const w = await mountWith(d, f)
      await w.find('[data-test="advance"]').trigger('click')
      await flushPromises()
      expect(f.mock.calls.some((c) => c[0] === '/api/admin/tournaments/7/advance' && c[1]?.method === 'POST')).toBe(true)
    }
    await run('league')
    expect(notify.success).toHaveBeenLastCalledWith('Liguilla final generada')
    await run('knockout')
    expect(notify.success).toHaveBeenLastCalledWith('Eliminatoria generada')
  })

  it('league tournaments title the first phase as a league', async () => {
    const d = detailFixture({ matches: [tMatch(1)] })
    d.tournament.status = 'groups'
    d.tournament.numGroups = 1
    const w = await mountWith(d)
    expect(w.find('[data-test="panel-groups"]').text()).toContain('Liga')
  })

  it('final_league: edits final league matches and offers no advance button', async () => {
    const d = detailFixture({
      matches: [tMatch(1, { status: 'played', homeScore: 1, awayScore: 0 }), tMatch(5, { stage: 'final_league', groupLabel: null })],
      ties: [],
      finalStandings: [standing(1, 1)],
    })
    d.tournament.status = 'final_league'
    d.tournament.finalFormat = 'league'
    const w = await mountWith(d)
    expect(w.find('[data-test="panel-final-league"] [data-test="score-editor"]').exists()).toBe(true)
    expect(w.find('[data-test="advance"]').exists()).toBe(false)
    expect(w.find('[data-test="panel-groups"] [data-test="score-editor"]').exists()).toBe(false)
  })

  describe('two-legged knockout', () => {
    const ko = (id: number, over = {}) => tMatch(id, { stage: 'knockout', groupLabel: null, ...over })
    function twoLegged(leg1Played: boolean, extra: Partial<TournamentDetail> = {}) {
      const leg1 = ko(10, leg1Played
        ? { leg: 1, homeEntryId: 1, awayEntryId: 2, homeScore: 2, awayScore: 1, status: 'played' }
        : { leg: 1, homeEntryId: 1, awayEntryId: 2 })
      const leg2 = ko(11, { leg: 2, homeEntryId: 2, awayEntryId: 1 })
      const d = detailFixture({ matches: [leg1, leg2], ties: [tie([leg1, leg2])], ...extra })
      d.tournament.status = 'knockout'
      d.tournament.knockoutLegs = 2
      return d
    }

    it('renders one score editor per leg and locks leg 2 until leg 1 is played', async () => {
      let w = await mountWith(twoLegged(false))
      let editors = w.findAll('[data-test="panel-knockout"] [data-test="score-editor"]')
      expect(editors).toHaveLength(2)
      expect(editors[1]!.find('[data-test="save"]').attributes('disabled')).toBeDefined()
      w = await mountWith(twoLegged(true))
      editors = w.findAll('[data-test="panel-knockout"] [data-test="score-editor"]')
      expect(editors[1]!.find('[data-test="save"]').attributes('disabled')).toBeUndefined()
    })

    it('asks for penalties on leg 2 only when the aggregate ends level and posts them', async () => {
      const d = twoLegged(true)
      const f = vi.fn().mockResolvedValue(jsonResponse(d))
      const w = await mountWith(d, f)
      const leg2 = w.findAll('[data-test="panel-knockout"] [data-test="score-editor"]')[1]!
      // Leg 1 was 2-1 for P1; leg 2 home is P2, so 1-0 makes the aggregate 2-2.
      await leg2.find('[data-test="home-score"]').setValue('1')
      await leg2.find('[data-test="away-score"]').setValue('0')
      expect(leg2.find('[data-test="penalties"]').exists()).toBe(true)
      await leg2.find('[data-test="penalties"]').setValue('away')
      await leg2.trigger('submit')
      await flushPromises()
      const put = f.mock.calls.find((c) => c[1]?.method === 'PUT')!
      expect(put[0]).toBe('/api/admin/tournaments/7/matches/11')
      expect(JSON.parse(put[1].body)).toEqual({ homeScore: 1, awayScore: 0, penaltiesWinner: 'away' })
    })

    it('shows a separate editor for the third-place match', async () => {
      const third = ko(20, { stage: 'third_place', round: 2, homeEntryId: 3, awayEntryId: 4 })
      const w = await mountWith(twoLegged(true, { thirdPlace: tie([third]), matches: [third] }))
      const card = w.find('[data-test="third-place-editors"]')
      expect(card.exists()).toBe(true)
      expect(card.findAll('[data-test="score-editor"]')).toHaveLength(1)
    })

    it('single-leg tournaments keep one editor per match with no leg label', async () => {
      const d = detailFixture({
        matches: [ko(3, { round: 1, homeEntryId: 1, awayEntryId: 3 })],
        ties: [tie([ko(3, { round: 1, homeEntryId: 1, awayEntryId: 3 })])],
      })
      const w = await mountWith(d)
      expect(w.findAll('[data-test="panel-knockout"] [data-test="score-editor"]')).toHaveLength(1)
      expect(w.find('[data-test="leg-label"]').exists()).toBe(false)
    })
  })

  it('finished: shows the champion', async () => {
    const d = detailFixture({ champion: 1 })
    d.tournament.status = 'finished'
    const w = await mountWith(d)
    expect(w.find('[data-test="champion"]').text()).toContain('P1')
    expect(w.find('[data-test="panel-groups"] [data-test="score-editor"]').exists()).toBe(false)
  })

  it('titles knockout rounds like the public view', async () => {
    const mk = (id: number, round: number) => tMatch(id, { stage: 'knockout', groupLabel: null, round, homeEntryId: 1, awayEntryId: 2 })
    const ms = [mk(1, 1), mk(2, 2)]
    const d = detailFixture({ matches: ms, ties: ms.map((m) => tie([m])) })
    d.tournament.status = 'knockout'
    const w = await mountWith(d)
    expect(w.findAll('[data-test="round-title"]').map((h) => h.text())).toEqual(['Semifinales', 'Final'])
  })

  it('draft without patch: no team selects', async () => {
    const d = detailFixture()
    d.tournament.status = 'draft'
    const w = await mountWith(d)
    expect(w.find('[data-test="team"]').exists()).toBe(false)
  })

  describe('draft with a patch', () => {
    function patched() {
      const d = detailFixture()
      d.tournament.status = 'draft'
      d.tournament.numGroups = 1
      d.tournament.patchId = 9
      d.tournament.patchName = 'Evo'
      d.entries = d.entries.slice(0, 2)
      d.entries[0] = { ...d.entries[0]!, teamIndex: 0, teamName: 'Brasil' }
      const f = vi.fn().mockImplementation((url: string, init?: RequestInit) => {
        if (url === '/api/admin/patches/9/teams') return Promise.resolve(jsonResponse(teams))
        if (init?.method === 'PUT') return Promise.resolve(jsonResponse({}))
        return Promise.resolve(jsonResponse(d))
      })
      return { d, f }
    }

    it('lists teams as "<abbr> <name>", disables teams used by other rows and preselects saved ones', async () => {
      const { d, f } = patched()
      const w = await mountWith(d, f)
      const selects = w.findAll('[data-test="team"]')
      expect(selects).toHaveLength(2)
      expect((selects[0]!.element as HTMLSelectElement).value).toBe('0')
      const second = selects[1]!.findAll('option')
      expect(second.map((o) => o.text())).toEqual(['Sin equipo', 'BRA Brasil', 'CHI Chile', 'BOC Boca'])
      expect(second[1]!.attributes('disabled')).toBeDefined()
      expect(second[2]!.attributes('disabled')).toBeUndefined()
      expect(selects[0]!.findAll('option')[1]!.attributes('disabled')).toBeUndefined()
    })

    it('filters the team list as the admin types', async () => {
      const { d, f } = patched()
      const w = await mountWith(d, f)
      await w.findAll('[data-test="team-filter"]')[1]!.setValue('boc')
      expect(w.findAll('[data-test="team"]')[1]!.findAll('option').map((o) => o.text())).toEqual(['Sin equipo', 'BOC Boca'])
    })

    it('saves the new entries shape with team indexes', async () => {
      const { d, f } = patched()
      const w = await mountWith(d, f)
      await w.findAll('[data-test="team"]')[1]!.setValue('2')
      await w.find('[data-test="save-entries"]').trigger('click')
      await flushPromises()
      const put = f.mock.calls.find((c) => c[1]?.method === 'PUT')!
      expect(put[0]).toBe('/api/admin/tournaments/7/entries')
      expect(JSON.parse(put[1].body)).toEqual({
        entries: [{ playerId: 101, teamIndex: 0 }, { playerId: 102, teamIndex: 2 }],
      })
    })
  })

  it('draft without patch sends teamIndex null in the new shape', async () => {
    const d = detailFixture()
    d.tournament.status = 'draft'
    const f = vi.fn().mockImplementation((_u: string, init?: RequestInit) => Promise.resolve(jsonResponse(init?.method === 'PUT' ? {} : d)))
    const w = await mountWith(d, f)
    await w.find('[data-test="save-entries"]').trigger('click')
    await flushPromises()
    const put = f.mock.calls.find((c) => c[1]?.method === 'PUT')!
    expect(JSON.parse(put[1].body).entries[0]).toEqual({ playerId: 101, teamIndex: null })
    expect(notify.success).toHaveBeenCalledWith('Lista de jugadores guardada')
  })

  it('toasts after a draw and after generating the knockout, but not on failure', async () => {
    const d = detailFixture()
    d.tournament.status = 'draft'
    d.tournament.numGroups = 2
    const f = vi.fn().mockImplementation((_u: string, init?: RequestInit) => Promise.resolve(jsonResponse(init?.method === 'PUT' || init?.method === 'POST' ? {} : d)))
    const w = await mountWith(d, f)
    await w.find('[data-test="draw-random"]').trigger('click')
    await flushPromises()
    expect(notify.success).toHaveBeenCalledWith('Grupos sorteados')

    notify.success.mockClear()
    const failing = vi.fn().mockImplementation((_u: string, init?: RequestInit) =>
      Promise.resolve(init?.method === 'POST' ? jsonResponse({ type: 'x', title: 'E', status: 409, detail: 'Ya sorteado' }, 409) : jsonResponse(init?.method === 'PUT' ? {} : d)))
    const w2 = await mountWith(d, failing)
    await w2.find('[data-test="draw-random"]').trigger('click')
    await flushPromises()
    expect(w2.find('[data-test="error"]').text()).toBe('Ya sorteado')
    expect(notify.success).not.toHaveBeenCalled()

    const g = detailFixture()
    g.tournament.status = 'groups'
    g.matches = [tMatch(1, { status: 'played', homeScore: 1, awayScore: 0 })]
    const w3 = await mountWith(g)
    await w3.find('[data-test="advance"]').trigger('click')
    await flushPromises()
    expect(notify.success).toHaveBeenCalledWith('Eliminatoria generada')
  })

  describe('knockout-only tournaments', () => {
    const koOnly = (status: TournamentDetail['tournament']['status'], over: Partial<TournamentDetail> = {}) => {
      const d = detailFixture({ standings: {}, ...over })
      d.tournament.status = status
      d.tournament.groupStage = false
      d.tournament.numGroups = 1
      d.entries = d.entries.map((e) => ({ ...e, groupLabel: null }))
      return d
    }

    it('draft: needs only 2 players and labels the draw as a bracket', async () => {
      const d = koOnly('draft')
      d.entries = d.entries.slice(0, 1)
      let w = await mountWith(d)
      expect(w.find('[data-test="draw-random"]').attributes('disabled')).toBeDefined()
      expect(w.find('[data-test="draw-random"]').text()).toBe('Sortear cuadro (aleatorio)')
      expect(w.find('[data-test="draw-seeded"]').text()).toBe('Sortear cuadro (por orden)')
      expect(w.text()).toContain('al menos 2 jugadores')
      d.entries = koOnly('draft').entries.slice(0, 2)
      w = await mountWith(d)
      expect(w.find('[data-test="draw-random"]').attributes('disabled')).toBeUndefined()
    })

    it('draft: warns that third place needs 4 players but still lets the backend decide', async () => {
      const d = koOnly('draft')
      d.tournament.thirdPlace = true
      d.entries = d.entries.slice(0, 3)
      const w = await mountWith(d)
      expect(w.find('[data-test="third-place-hint"]').exists()).toBe(true)
      expect(w.find('[data-test="draw-random"]').attributes('disabled')).toBeUndefined()
    })

    it('draw posts the mode, toasts the bracket and surfaces a 422', async () => {
      const d = koOnly('draft')
      const f = vi.fn().mockImplementation((_u: string, init?: RequestInit) => Promise.resolve(jsonResponse(init?.method === 'PUT' || init?.method === 'POST' ? {} : d)))
      const w = await mountWith(d, f)
      await w.find('[data-test="draw-seeded"]').trigger('click')
      await flushPromises()
      expect(f.mock.calls.some((c) => c[0] === '/api/admin/tournaments/7/draw' && JSON.parse(c[1].body).mode === 'seeded')).toBe(true)
      expect(notify.success).toHaveBeenCalledWith('Cuadro sorteado')

      notify.success.mockClear()
      const failing = vi.fn().mockImplementation((_u: string, init?: RequestInit) =>
        Promise.resolve(init?.method === 'POST' ? jsonResponse({ type: 'x', title: 'E', status: 422, detail: 'El tercer puesto necesita al menos 4 inscripciones' }, 422) : jsonResponse(init?.method === 'PUT' ? {} : d)))
      const w2 = await mountWith(d, failing)
      await w2.find('[data-test="draw-random"]').trigger('click')
      await flushPromises()
      expect(w2.find('[data-test="error"]').text()).toContain('4 inscripciones')
      expect(notify.success).not.toHaveBeenCalled()
    })

    it('knockout: no group panel nor advance button, bracket and third place editable', async () => {
      const m = tMatch(3, { stage: 'knockout', groupLabel: null, homeEntryId: 1, awayEntryId: 2 })
      const third = tie([tMatch(4, { stage: 'third_place', groupLabel: null, homeEntryId: 3, awayEntryId: 4 })])
      const w = await mountWith(koOnly('knockout', { matches: [m], ties: [tie([m])], thirdPlace: third }))
      expect(w.find('[data-test="panel-groups"]').exists()).toBe(false)
      expect(w.find('[data-test="advance"]').exists()).toBe(false)
      expect(w.find('[data-test="panel-draft"]').exists()).toBe(false)
      expect(w.findAll('[data-test="panel-knockout"] [data-test="score-editor"]')).toHaveLength(2)
    })

    it('finished: shows the champion and keeps the bracket editable', async () => {
      const m = tMatch(3, { stage: 'knockout', groupLabel: null, homeScore: 1, awayScore: 0, status: 'played', winnerEntryId: 1 })
      const w = await mountWith(koOnly('finished', { matches: [m], ties: [tie([m])], champion: 1 }))
      expect(w.find('[data-test="champion"]').text()).toContain('P1')
      expect(w.find('[data-test="panel-groups"]').exists()).toBe(false)
      expect(w.findAll('[data-test="panel-knockout"] [data-test="score-editor"]')).toHaveLength(1)
    })
  })

  describe('delete and reset', () => {
    const statuses = ['draft', 'groups', 'final_league', 'knockout', 'finished'] as const
    const withStatus = (status: (typeof statuses)[number]) => {
      const d = detailFixture()
      d.tournament.status = status
      return d
    }
    const methodCalls = (f: ReturnType<typeof vi.fn>, m: string) => f.mock.calls.filter((c) => c[1]?.method === m)

    it.each(statuses)('offers delete for %s', async (status) => {
      const w = await mountWith(withStatus(status))
      expect(w.find('[data-test="delete-tournament"]').exists()).toBe(true)
    })

    it('offers reset only when not in draft', async () => {
      expect((await mountWith(withStatus('draft'))).find('[data-test="reset-tournament"]').exists()).toBe(false)
      for (const status of statuses.slice(1)) {
        expect((await mountWith(withStatus(status))).find('[data-test="reset-tournament"]').text()).toBe('Volver a borrador')
      }
    })

    it('reset confirms (danger), posts, toasts and shows the draft panel', async () => {
      const draft = withStatus('draft')
      draft.matches = []
      const f = vi.fn().mockImplementation((_u: string, init?: RequestInit) =>
        Promise.resolve(jsonResponse(init?.method === 'POST' ? draft : withStatus('knockout'))))
      const w = await mountWith(withStatus('knockout'), f)
      await w.find('[data-test="reset-tournament"]').trigger('click')
      await flushPromises()
      expect(notify.confirm).toHaveBeenCalledWith(expect.objectContaining({ danger: true, text: expect.stringContaining('resultados') }))
      expect(methodCalls(f, 'POST')[0]?.[0]).toBe('/api/admin/tournaments/7/reset')
      expect(notify.success).toHaveBeenCalledWith('Torneo devuelto a borrador')
      expect(w.find('[data-test="panel-draft"]').exists()).toBe(true)
      expect(w.find('[data-test="reset-tournament"]').exists()).toBe(false)
    })

    it('reset does nothing when the confirm is rejected', async () => {
      const f = vi.fn().mockResolvedValue(jsonResponse(withStatus('groups')))
      const w = await mountWith(withStatus('groups'), f)
      notify.confirm.mockResolvedValue(false)
      await w.find('[data-test="reset-tournament"]').trigger('click')
      await flushPromises()
      expect(methodCalls(f, 'POST')).toHaveLength(0)
    })

    it('delete confirms (danger), calls DELETE, toasts and leaves for the list', async () => {
      const f = vi.fn().mockImplementation((_u: string, init?: RequestInit) =>
        Promise.resolve(init?.method === 'DELETE' ? new Response(null, { status: 204 }) : jsonResponse(withStatus('finished'))))
      const w = await mountWith(withStatus('finished'), f)
      const router = w.vm.$router
      const push = vi.spyOn(router, 'push')
      await w.find('[data-test="delete-tournament"]').trigger('click')
      await flushPromises()
      expect(notify.confirm).toHaveBeenCalledWith(expect.objectContaining({ danger: true }))
      expect(methodCalls(f, 'DELETE')[0]?.[0]).toBe('/api/admin/tournaments/7')
      expect(notify.success).toHaveBeenCalledWith('Torneo eliminado')
      expect(push).toHaveBeenCalledWith('/admin/tournaments')
    })

    it('delete failure shows the error and stays on the page', async () => {
      const f = vi.fn().mockImplementation((_u: string, init?: RequestInit) =>
        Promise.resolve(init?.method === 'DELETE' ? jsonResponse({ type: 'x', title: 'E', status: 500, detail: 'falló' }, 500) : jsonResponse(withStatus('groups'))))
      const w = await mountWith(withStatus('groups'), f)
      const push = vi.spyOn(w.vm.$router, 'push')
      await w.find('[data-test="delete-tournament"]').trigger('click')
      await flushPromises()
      expect(w.find('[data-test="error"]').text()).toBe('falló')
      expect(push).not.toHaveBeenCalled()
      expect(notify.success).not.toHaveBeenCalled()
    })
  })
})
