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
    const w = mountView(f).then((x) => x)
    const view = await w
    await view.find('[data-test="num-groups"]').setValue('9')
    await view.find('[data-test="qualifiers"]').setValue('5')
    await view.find('form').trigger('submit')
    expect(view.find('[data-test="err-name"]').exists()).toBe(true)
    expect(view.find('[data-test="err-groups"]').exists()).toBe(true)
    expect(view.find('[data-test="err-qualifiers"]').exists()).toBe(true)
    expect(f).toHaveBeenCalledTimes(1)
  })

  it('submits a valid form and lists the created tournament', async () => {
    const created = detailFixture().tournament
    const f = vi.fn().mockResolvedValueOnce(jsonResponse([])).mockResolvedValueOnce(jsonResponse(created))
    const w = await mountView(f)
    await w.find('[data-test="name"]').setValue('Copa Evo')
    await w.find('form').trigger('submit')
    await flushPromises()
    const call = f.mock.calls[1]!
    expect(call[0]).toBe('/api/admin/tournaments')
    expect(JSON.parse(call[1].body)).toEqual({ name: 'Copa Evo', numGroups: 2, qualifiersPerGroup: 2, groupLegs: 1 })
    expect(w.findAll('[data-test="tournament-row"]')).toHaveLength(1)
  })
})
