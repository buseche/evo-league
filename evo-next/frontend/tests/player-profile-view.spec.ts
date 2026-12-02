import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import PlayerProfileView from '@/views/PlayerProfileView.vue'
import { jsonResponse } from './fixtures'
import { publicProfile, sixProfile } from './profileFixtures'

async function mountAt(path: string, response: Response) {
  const f = vi.fn().mockResolvedValue(response)
  vi.stubGlobal('fetch', f)
  const pinia = createPinia()
  setActivePinia(pinia)
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/players/:id', component: PlayerProfileView }] })
  await router.push(path)
  const w = mount(PlayerProfileView, { global: { plugins: [pinia, router] } })
  await flushPromises()
  return { w, f, router }
}

beforeEach(() => vi.unstubAllGlobals())

describe('PlayerProfileView', () => {
  it('fetches only the public endpoint and renders name, record and sixserver profiles', async () => {
    const data = publicProfile({ sixProfiles: [sixProfile('ike-six'), sixProfile('ike-alt', { points: 900 })] })
    const { w, f } = await mountAt('/players/5', jsonResponse(data))
    expect(f.mock.calls.map((c) => c[0])).toEqual(['/api/players/5'])
    expect(w.find('[data-test="player-name"]').text()).toBe('ike')
    const stats = w.findAll('[data-test="stat"]').map((s) => s.text())
    expect(stats.some((t) => t.includes('Torneos') && t.includes('3'))).toBe(true)
    expect(stats.some((t) => t.includes('Ganados') && t.includes('7'))).toBe(true)
    const rows = w.findAll('[data-test="six-row"]')
    expect(rows).toHaveLength(2)
    expect(rows[0]?.text()).toContain('ike-six')
    expect(rows[0]?.text()).toContain('1500')
    expect(rows[0]?.text()).toContain('60')
  })

  it('shows no private data or avatar', async () => {
    const { w } = await mountAt('/players/5', jsonResponse({ ...publicProfile(), alias: 'LEAK', avatarUrl: '/api/me/avatar?v=x' }))
    expect(w.find('img').exists()).toBe(false)
    expect(w.text()).not.toContain('LEAK')
    expect(w.find('[data-test="trophies"]').exists()).toBe(false)
    expect(w.find('[data-test="sanction"]').exists()).toBe(false)
  })

  it('shows an empty state when there are no sixserver profiles', async () => {
    const { w } = await mountAt('/players/5', jsonResponse(publicProfile({ sixProfiles: [] })))
    expect(w.find('[data-test="six-row"]').exists()).toBe(false)
    expect(w.text()).toContain('Sin perfiles')
  })

  it('shows a 404 state', async () => {
    const { w } = await mountAt('/players/99', jsonResponse({ type: 'about:blank', title: 'Not Found', status: 404, detail: 'player not found' }, 404))
    expect(w.find('[data-test="not-found"]').exists()).toBe(true)
    expect(w.find('[data-test="player-name"]').exists()).toBe(false)
  })

  it('treats a non-numeric id as not found without calling the API', async () => {
    const { w, f } = await mountAt('/players/abc', jsonResponse(publicProfile()))
    expect(f).not.toHaveBeenCalled()
    expect(w.find('[data-test="not-found"]').exists()).toBe(true)
  })

  it.each(['1e3', '0x10', '1.0', '-1', '0', '+5', '%205'])('rejects the raw id %s without calling the API', async (raw) => {
    const { w, f } = await mountAt(`/players/${raw}`, jsonResponse(publicProfile()))
    expect(f).not.toHaveBeenCalled()
    expect(w.find('[data-test="not-found"]').exists()).toBe(true)
  })

  it('reloads when navigating to another player', async () => {
    const { f, router } = await mountAt('/players/5', jsonResponse(publicProfile()))
    await router.push('/players/6')
    await flushPromises()
    expect(f.mock.calls.map((c) => c[0])).toEqual(['/api/players/5', '/api/players/6'])
  })

  it('surfaces server errors inline', async () => {
    const { w } = await mountAt('/players/5', jsonResponse({ type: 'about:blank', title: 'x', status: 500, detail: 'boom' }, 500))
    expect(w.find('[data-test="error"]').text()).toContain('boom')
  })
})
