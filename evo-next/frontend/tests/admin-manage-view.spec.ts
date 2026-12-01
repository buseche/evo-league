import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import AdminTournamentManageView from '@/views/AdminTournamentManageView.vue'
import { detailFixture, jsonResponse, tMatch } from './fixtures'
import type { TournamentDetail } from '@/api/types'

async function mountWith(detail: TournamentDetail) {
  vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse(detail)))
  const pinia = createPinia()
  setActivePinia(pinia)
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/admin/tournaments/:id', component: AdminTournamentManageView }] })
  await router.push('/admin/tournaments/7')
  const w = mount(AdminTournamentManageView, { global: { plugins: [pinia, router] } })
  await flushPromises()
  return w
}

beforeEach(() => vi.unstubAllGlobals())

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
})
