import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import AdminTournamentsView from '@/views/AdminTournamentsView.vue'
import { detailFixture, jsonResponse } from './fixtures'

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

beforeEach(() => vi.unstubAllGlobals())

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
    expect(JSON.parse(call[1].body)).toEqual({ name: 'Copa Evo', numGroups: 2, qualifiersPerGroup: 2, groupLegs: 1 })
    expect(w.findAll('[data-test="tournament-row"]')).toHaveLength(1)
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
})
