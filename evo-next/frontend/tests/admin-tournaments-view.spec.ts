import { beforeEach, describe, expect, it, vi } from 'vitest'
import { notify, resetNotify } from './notifyMock'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import AdminTournamentsView from '@/views/AdminTournamentsView.vue'
import { detailFixture, jsonResponse } from './fixtures'

vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())

async function mountView(f: ReturnType<typeof vi.fn>) {
  vi.stubGlobal('fetch', f)
  const pinia = createPinia()
  setActivePinia(pinia)
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/:p(.*)*', component: { template: '<i/>' } }] })
  const w = mount(AdminTournamentsView, { global: { plugins: [pinia, router] } })
  await flushPromises()
  await w.find('[data-test="toggle-form"]').trigger('click')
  return w
}

beforeEach(() => {
  vi.unstubAllGlobals()
  resetNotify()
})

describe('AdminTournamentsView form', () => {
  it('requires a name and bounds groups/qualifiers without calling the API', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse([]))
    const view = await mountView(f)
    await view.find('[data-test="num-groups"]').setValue('9')
    await view.find('[data-test="qualifiers"]').setValue('5')
    await view.find('form').trigger('submit')
    expect(view.find('[data-test="err-name"]').exists()).toBe(true)
    expect(view.find('[data-test="err-groups"]').exists()).toBe(true)
    expect(view.find('[data-test="err-qualifiers"]').exists()).toBe(true)
    expect(f.mock.calls.filter((c) => c[1]?.method === 'POST')).toHaveLength(0)
  })

  it('submits a valid form and lists the created tournament', async () => {
    const created = detailFixture().tournament
    const f = vi.fn().mockImplementation((_u: string, init?: RequestInit) => Promise.resolve(jsonResponse(init?.method === 'POST' ? created : [])))
    const w = await mountView(f)
    await w.find('[data-test="name"]').setValue('Copa Evo')
    await w.find('form').trigger('submit')
    await flushPromises()
    const call = f.mock.calls.find((c) => c[1]?.method === 'POST')!
    expect(call[0]).toBe('/api/admin/tournaments')
    expect(JSON.parse(call[1].body)).toEqual({
      name: 'Copa Evo', numGroups: 2, qualifiersPerGroup: 2, groupLegs: 1,
      finalFormat: 'knockout', knockoutLegs: 1, finalLegs: 1, thirdPlace: false,
    })
    expect(w.findAll('[data-test="tournament-row"]')).toHaveLength(1)
    expect(notify.success).toHaveBeenCalledWith('Torneo creado')
  })

  describe('format selector', () => {
    const post = (f: ReturnType<typeof vi.fn>) => JSON.parse(f.mock.calls.find((c) => c[1]?.method === 'POST')![1].body)
    const okFetch = () => vi.fn().mockImplementation((_u: string, init?: RequestInit) =>
      Promise.resolve(jsonResponse(init?.method === 'POST' ? detailFixture().tournament : [])))

    it('shows groups and knockout fields by default and hides league-only ones', async () => {
      const w = await mountView(okFetch())
      expect(w.find('[data-test="num-groups"]').exists()).toBe(true)
      expect(w.find('[data-test="knockout-legs"]').exists()).toBe(true)
      expect(w.find('[data-test="final-legs"]').exists()).toBe(true)
      expect(w.find('[data-test="third-place"]').exists()).toBe(true)
      expect(w.find('[data-test="final-league-legs"]').exists()).toBe(false)
      expect(w.findAll('[data-test="final-format"] option').map((o) => o.text())).toEqual(['Eliminatoria', 'Liguilla final'])
    })

    it('league format hides the group count and offers no final phase', async () => {
      const w = await mountView(okFetch())
      await w.find('[data-test="format"]').setValue('league')
      expect(w.find('[data-test="num-groups"]').exists()).toBe(false)
      expect(w.findAll('[data-test="final-format"] option')).toHaveLength(3)
      await w.find('[data-test="final-format"]').setValue('none')
      expect(w.find('[data-test="qualifiers"]').exists()).toBe(false)
      expect(w.find('[data-test="knockout-legs"]').exists()).toBe(false)
      expect(w.find('[data-test="third-place"]').exists()).toBe(false)
    })

    it('final league shows only its own legs field', async () => {
      const w = await mountView(okFetch())
      await w.find('[data-test="final-format"]').setValue('league')
      expect(w.find('[data-test="final-league-legs"]').exists()).toBe(true)
      expect(w.find('[data-test="knockout-legs"]').exists()).toBe(false)
      expect(w.find('[data-test="third-place"]').exists()).toBe(false)
    })

    it('going back to groups drops the no-final option', async () => {
      const w = await mountView(okFetch())
      await w.find('[data-test="format"]').setValue('league')
      await w.find('[data-test="final-format"]').setValue('none')
      await w.find('[data-test="format"]').setValue('groups')
      expect((w.find('[data-test="final-format"]').element as HTMLSelectElement).value).toBe('knockout')
    })

    it('blocks third place with fewer than 4 qualifiers', async () => {
      const f = okFetch()
      const w = await mountView(f)
      await w.find('[data-test="name"]').setValue('Copa')
      await w.find('[data-test="qualifiers"]').setValue('1')
      await w.find('[data-test="third-place"]').setValue(true)
      await w.find('form').trigger('submit')
      expect(w.find('[data-test="err-third-place"]').exists()).toBe(true)
      expect(f.mock.calls.filter((c) => c[1]?.method === 'POST')).toHaveLength(0)
    })

    it('submits a two-legged league with no final phase', async () => {
      const f = okFetch()
      const w = await mountView(f)
      await w.find('[data-test="name"]').setValue('Liga')
      await w.find('[data-test="format"]').setValue('league')
      await w.find('[data-test="final-format"]').setValue('none')
      await w.find('[data-test="legs"]').setValue(2)
      await w.find('form').trigger('submit')
      await flushPromises()
      expect(post(f)).toEqual({ name: 'Liga', numGroups: 1, qualifiersPerGroup: 1, groupLegs: 2, finalFormat: 'none' })
    })

    it('submits knockout legs, final legs and third place', async () => {
      const f = okFetch()
      const w = await mountView(f)
      await w.find('[data-test="name"]').setValue('Copa')
      await w.find('[data-test="knockout-legs"]').setValue(2)
      await w.find('[data-test="final-legs"]').setValue(2)
      await w.find('[data-test="third-place"]').setValue(true)
      await w.find('form').trigger('submit')
      await flushPromises()
      expect(post(f)).toMatchObject({ finalFormat: 'knockout', knockoutLegs: 2, finalLegs: 2, thirdPlace: true })
    })
  })

  it('does not toast when creation fails', async () => {
    const f = vi.fn().mockImplementation((_u: string, init?: RequestInit) => Promise.resolve(init?.method === 'POST' ? jsonResponse({ type: 'x', title: 'E', status: 422, detail: 'Nombre duplicado' }, 422) : jsonResponse([])))
    const w = await mountView(f)
    await w.find('[data-test="name"]').setValue('Copa Evo')
    await w.find('form').trigger('submit')
    await flushPromises()
    expect(w.find('[data-test="error"]').text()).toBe('Nombre duplicado')
    expect(notify.success).not.toHaveBeenCalled()
  })

  it('offers patches in the form and sends patchId when chosen', async () => {
    const patches = [{ id: 4, name: 'Evo 2026', sixPatchHash: null, importedAt: '2026-03-05T14:30:00Z', teamCount: 1, playerCount: 1 }]
    const created = { ...detailFixture().tournament, patchId: 4, patchName: 'Evo 2026' }
    const f = vi.fn().mockImplementation((url: string, init?: RequestInit) => {
      if (url === '/api/admin/patches') return Promise.resolve(jsonResponse(patches))
      if (init?.method === 'POST') return Promise.resolve(jsonResponse(created))
      return Promise.resolve(jsonResponse([]))
    })
    const w = await mountView(f)
    expect(w.findAll('[data-test="patch"] option')).toHaveLength(2)
    await w.find('[data-test="name"]').setValue('Copa Evo')
    await w.find('[data-test="patch"]').setValue(4)
    await w.find('form').trigger('submit')
    await flushPromises()
    const post = f.mock.calls.find((c) => c[1]?.method === 'POST')!
    expect(JSON.parse(post[1].body)).toMatchObject({ name: 'Copa Evo', patchId: 4 })
    expect(w.find('[data-test="tournament-row"]').text()).toContain('Evo 2026')
  })

  describe('delete and reset', () => {
    const statuses = ['draft', 'groups', 'final_league', 'knockout', 'finished'] as const
    const row = (status: (typeof statuses)[number]) => ({ ...detailFixture().tournament, status })
    const setup = async (status: (typeof statuses)[number] = 'draft') => {
      let current = row(status)
      const f = vi.fn().mockImplementation((u: string, init?: RequestInit) => {
        if (init?.method === 'DELETE') return Promise.resolve(new Response(null, { status: 204 }))
        if (init?.method === 'POST' && u.endsWith('/reset')) {
          current = row('draft')
          return Promise.resolve(jsonResponse({ ...detailFixture(), tournament: current }))
        }
        return Promise.resolve(jsonResponse([current]))
      })
      const w = await mountView(f)
      const calls = (m: string) => f.mock.calls.filter((c) => c[1]?.method === m)
      return { w, f, calls }
    }
    const click = async (w: Awaited<ReturnType<typeof mountView>>, sel: string) => {
      await w.find(sel).trigger('click')
      await flushPromises()
    }

    it.each(statuses)('offers Eliminar for status %s', async (status) => {
      const { w } = await setup(status)
      expect(w.find('[data-test="delete"]').exists()).toBe(true)
    })

    it('offers Volver a borrador only for non-draft rows', async () => {
      expect((await setup('draft')).w.find('[data-test="reset"]').exists()).toBe(false)
      for (const status of statuses.slice(1)) {
        const { w } = await setup(status)
        expect(w.find('[data-test="reset"]').text()).toBe('Volver a borrador')
      }
    })

    it('does not call the API when the confirm resolves false', async () => {
      const { w, calls } = await setup('groups')
      notify.confirm.mockResolvedValue(false)
      await click(w, '[data-test="delete"]')
      await click(w, '[data-test="reset"]')
      expect(calls('DELETE')).toHaveLength(0)
      expect(calls('POST')).toHaveLength(0)
      expect(notify.success).not.toHaveBeenCalled()
    })

    it('deletes any status after a danger confirm that warns about the loss', async () => {
      const { w, calls } = await setup('finished')
      await click(w, '[data-test="delete"]')
      expect(notify.confirm).toHaveBeenCalledWith(expect.objectContaining({ danger: true, text: expect.stringContaining('grupos') }))
      expect(calls('DELETE')).toHaveLength(1)
      expect(notify.success).toHaveBeenCalledWith('Torneo eliminado')
      expect(w.findAll('[data-test="tournament-row"]')).toHaveLength(0)
    })

    it('resets to draft after a danger confirm and refreshes the list', async () => {
      const { w, calls, f } = await setup('knockout')
      await click(w, '[data-test="reset"]')
      expect(notify.confirm).toHaveBeenCalledWith(expect.objectContaining({ danger: true, text: expect.stringContaining('resultados') }))
      expect(calls('POST')[0]?.[0]).toBe('/api/admin/tournaments/7/reset')
      expect(notify.success).toHaveBeenCalledWith('Torneo devuelto a borrador')
      expect(f.mock.calls.filter((c) => c[0] === '/api/tournaments').length).toBeGreaterThanOrEqual(2)
      expect(w.find('[data-test="reset"]').exists()).toBe(false)
    })

    it('shows the error and no toast when the reset fails', async () => {
      const f = vi.fn().mockImplementation((_u: string, init?: RequestInit) =>
        Promise.resolve(init?.method === 'POST' ? jsonResponse({ type: 'x', title: 'C', status: 409, detail: 'conflicto' }, 409) : jsonResponse([row('groups')])))
      const w = await mountView(f)
      await click(w, '[data-test="reset"]')
      expect(w.find('[data-test="error"]').text()).toBe('conflicto')
      expect(notify.success).not.toHaveBeenCalled()
    })
  })

  describe('knockout-only format', () => {
    const post = (f: ReturnType<typeof vi.fn>) => JSON.parse(f.mock.calls.find((c) => c[1]?.method === 'POST')![1].body)
    const okFetch = () => vi.fn().mockImplementation((_u: string, init?: RequestInit) =>
      Promise.resolve(jsonResponse(init?.method === 'POST' ? detailFixture().tournament : [])))

    it('offers the option and hides group, qualifier and final-phase fields', async () => {
      const w = await mountView(okFetch())
      expect(w.findAll('[data-test="format"] option').map((o) => o.text())).toContain('Eliminatorias directas')
      await w.find('[data-test="format"]').setValue('knockout')
      for (const k of ['num-groups', 'legs', 'final-format', 'qualifiers', 'final-league-legs']) {
        expect(w.find(`[data-test="${k}"]`).exists()).toBe(false)
      }
      for (const k of ['knockout-legs', 'final-legs', 'third-place']) expect(w.find(`[data-test="${k}"]`).exists()).toBe(true)
      expect(w.text()).toContain('al menos 4 jugadores')
    })

    it('submits the knockout-only payload', async () => {
      const f = okFetch()
      const w = await mountView(f)
      await w.find('[data-test="name"]').setValue('Copa')
      await w.find('[data-test="format"]').setValue('knockout')
      await w.find('[data-test="knockout-legs"]').setValue('2')
      await w.find('[data-test="third-place"]').setValue(true)
      await w.find('form').trigger('submit')
      await flushPromises()
      expect(post(f)).toEqual({ name: 'Copa', groupStage: false, finalFormat: 'knockout', knockoutLegs: 2, finalLegs: 1, thirdPlace: true })
    })
  })
})
