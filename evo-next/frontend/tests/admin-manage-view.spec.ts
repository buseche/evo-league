import { beforeEach, describe, expect, it, vi } from 'vitest'
import { notify, resetNotify } from './notifyMock'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import AdminTournamentManageView from '@/views/AdminTournamentManageView.vue'
import { detailFixture, jsonResponse, tMatch } from './fixtures'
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
    expect(w.find('[data-test="knockout"]').attributes('disabled')).toBeDefined()
    d.matches = [tMatch(1, { status: 'played', homeScore: 1, awayScore: 0 }), tMatch(2, { status: 'played', homeScore: 0, awayScore: 0 })]
    w = await mountWith(d)
    expect(w.find('[data-test="knockout"]').attributes('disabled')).toBeUndefined()
  })

  it('finished: read-only with champion', async () => {
    const d = detailFixture({ champion: 1 })
    d.tournament.status = 'finished'
    const w = await mountWith(d)
    expect(w.find('[data-test="champion"]').text()).toContain('P1')
    expect(w.find('[data-test="score-editor"]').exists()).toBe(false)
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
    await w3.find('[data-test="knockout"]').trigger('click')
    await flushPromises()
    expect(notify.success).toHaveBeenCalledWith('Eliminatoria generada')
  })
})
