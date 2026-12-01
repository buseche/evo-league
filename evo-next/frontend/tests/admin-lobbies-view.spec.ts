import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { notify, resetNotify } from './notifyMock'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { useAuthStore } from '@/stores/auth'
import AdminLobbiesView from '@/views/AdminLobbiesView.vue'
import { jsonResponse, lobby, running, serverStatusFixture, stateFixture } from './fixtures'
import type { LobbiesState } from '@/api/types'

vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())

type Handler = (init: RequestInit | undefined) => Response | Promise<Response>

// Routes by "METHOD path" so tests do not depend on call order.
function mockFetch(routes: Record<string, Handler>) {
  const f = vi.fn((url: string, init?: RequestInit) => {
    const key = `${init?.method ?? 'GET'} ${url}`
    const h = routes[key]
    return Promise.resolve(h ? h(init) : new Response(null, { status: 404 }))
  })
  vi.stubGlobal('fetch', f)
  return f
}
const calls = (f: ReturnType<typeof mockFetch>, key: string) => f.mock.calls.filter(([u, i]) => `${(i as RequestInit | undefined)?.method ?? 'GET'} ${u}` === key)

async function mountView(state: LobbiesState, extra: Record<string, Handler> = {}, permissions: string[] = ['lobbies.manage', 'server.restart']) {
  const f = mockFetch({
    'GET /api/admin/lobbies': () => jsonResponse(state),
    'GET /api/server/status': () => jsonResponse(serverStatusFixture),
    ...extra,
  })
  const pinia = createPinia()
  setActivePinia(pinia)
  useAuthStore().user = { id: 1, name: 'a', isAdmin: false, roles: [], permissions }
  const w = mount(AdminLobbiesView, { global: { plugins: [pinia] } })
  await flushPromises()
  return { w, f }
}

const pendingState = stateFixture({
  lobbies: [lobby(1, 1), lobby(2, 2, { name: 'Elite', type: 'A,3B' })],
  running: [running(1), running(2, { name: 'Elite', type: 'A' })],
  pending: true,
})

beforeEach(() => {
  vi.unstubAllGlobals()
  resetNotify()
})
afterEach(() => vi.useRealTimers())

describe('AdminLobbiesView', () => {
  it('lists lobbies and the start time', async () => {
    const { w } = await mountView(stateFixture())
    expect(w.findAll('[data-test="lobby-row"]')).toHaveLength(3)
    expect(w.find('[data-test="started-at"]').text()).toContain('En ejecución desde')
    expect(w.find('[data-test="pending-banner"]').exists()).toBe(false)
  })

  it('shows the pending banner with a configured vs running diff highlighting changed rows', async () => {
    const { w } = await mountView(pendingState)
    const banner = w.find('[data-test="pending-banner"]')
    expect(banner.classes()).toContain('alert-warning')
    expect(banner.text()).toContain('Cambios pendientes de aplicar')
    expect(banner.text()).toContain('Configurado')
    expect(banner.text()).toContain('En ejecución')
    expect(w.findAll('[data-test="diff-row-changed"]')).toHaveLength(1)
    expect(w.find('[data-test="diff-row-changed"]').text()).toContain('Restringido: A, 3B')
    expect(w.findAll('[data-test="diff-row"]')).toHaveLength(1)
    expect(w.find('[data-test="apply"]').attributes('disabled')).toBeUndefined()
  })

  it('disables apply with an explanation when restart is not configured', async () => {
    const { w } = await mountView({ ...pendingState, restartConfigured: false })
    expect(w.find('[data-test="apply"]').attributes('disabled')).toBeDefined()
    expect(w.find('[data-test="not-configured"]').exists()).toBe(true)
  })

  it('hides apply without server.restart and explains that another admin must apply', async () => {
    const { w } = await mountView(pendingState, {}, ['lobbies.manage'])
    expect(w.find('[data-test="apply"]').exists()).toBe(false)
    expect(w.find('[data-test="needs-restart-permission"]').text()).toContain('otro administrador')
    expect(w.find('[data-test="pending-banner"]').exists()).toBe(true)
  })

  it('shows apply with server.restart and no explanatory note', async () => {
    const { w } = await mountView(pendingState)
    expect(w.find('[data-test="apply"]').exists()).toBe(true)
    expect(w.find('[data-test="needs-restart-permission"]').exists()).toBe(false)
  })

  it('offers to import running lobbies when the configured list is empty', async () => {
    const state = stateFixture({ lobbies: [], running: [running(1, { source: 'yaml' })], pending: false })
    const { w, f } = await mountView(state, {
      'POST /api/admin/lobbies/import-running': () => jsonResponse({ lobbies: [lobby(7, 1)] }, 201),
    })
    const banner = w.find('[data-test="import-banner"]')
    expect(banner.classes()).toContain('alert-info')
    expect(banner.text()).toContain('El servidor usa la configuración del archivo (yaml)')
    await w.find('[data-test="import"]').trigger('click')
    await flushPromises()
    expect(calls(f, 'POST /api/admin/lobbies/import-running')).toHaveLength(1)
    expect(w.findAll('[data-test="lobby-row"]')).toHaveLength(1)
    expect(w.find('[data-test="import-banner"]').exists()).toBe(false)
    expect(notify.success).toHaveBeenCalledWith('Lobbies importados')
  })

  it('opens the modal with online users and restarts only after the explicit confirm', async () => {
    const doneState = stateFixture({ lobbies: pendingState.lobbies, running: [running(1), running(2, { name: 'Elite', type: 'A,3B' })] })
    let polled = 0
    const { w, f } = await mountView(pendingState, {
      'POST /api/admin/server/restart': () => jsonResponse({ accepted: true, onlineUsers: 12 }, 202),
    })
    vi.useFakeTimers()
    await w.find('[data-test="apply"]').trigger('click')
    await flushPromises()
    expect(calls(f, 'GET /api/server/status')).toHaveLength(1)
    expect(w.find('[data-test="restart-modal"]').exists()).toBe(true)
    expect(w.find('[data-test="online-users"]').text()).toBe('12 jugadores conectados serán desconectados')
    expect(calls(f, 'POST /api/admin/server/restart')).toHaveLength(0)

    await w.find('[data-test="modal-cancel"]').trigger('click')
    expect(w.find('[data-test="restart-modal"]').exists()).toBe(false)
    expect(calls(f, 'POST /api/admin/server/restart')).toHaveLength(0)

    f.mockImplementation((url: string, init?: RequestInit) => {
      const method = init?.method ?? 'GET'
      if (method === 'POST') return Promise.resolve(jsonResponse({ accepted: true, onlineUsers: 12 }, 202))
      if (url === '/api/server/status') return Promise.resolve(jsonResponse(serverStatusFixture))
      polled++
      return Promise.resolve(jsonResponse(doneState))
    })
    await w.find('[data-test="apply"]').trigger('click')
    await flushPromises()
    await w.find('[data-test="modal-confirm"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-test="restarting"]').text()).toContain('Reiniciando servidor...')
    await vi.advanceTimersByTimeAsync(3000)
    await flushPromises()
    expect(polled).toBe(1)
    expect(w.find('[data-test="restarting"]').exists()).toBe(false)
    expect(w.find('[data-test="restart-success"]').exists()).toBe(true)
    expect(notify.info).toHaveBeenCalledWith('Reiniciando el servidor...')
    expect(w.find('[data-test="pending-banner"]').exists()).toBe(false)
  })

  it('shows a timeout warning when the server never comes back', async () => {
    const { w, f } = await mountView(pendingState)
    vi.useFakeTimers()
    f.mockImplementation((url: string, init?: RequestInit) => {
      if (init?.method === 'POST') return Promise.resolve(jsonResponse({ accepted: true, onlineUsers: 0 }, 202))
      if (url === '/api/server/status') return Promise.resolve(jsonResponse(serverStatusFixture))
      return Promise.resolve(jsonResponse(pendingState))
    })
    await w.find('[data-test="apply"]').trigger('click')
    await flushPromises()
    await w.find('[data-test="modal-confirm"]').trigger('click')
    await vi.advanceTimersByTimeAsync(90_000)
    await flushPromises()
    expect(w.find('[data-test="restart-timeout"]').text()).toContain('90 segundos')
  })

  it('stops polling when the view unmounts', async () => {
    const { w, f } = await mountView(pendingState)
    vi.useFakeTimers()
    f.mockImplementation((url: string, init?: RequestInit) => {
      if (init?.method === 'POST') return Promise.resolve(jsonResponse({ accepted: true, onlineUsers: 0 }, 202))
      if (url === '/api/server/status') return Promise.resolve(jsonResponse(serverStatusFixture))
      return Promise.resolve(jsonResponse(pendingState))
    })
    await w.find('[data-test="apply"]').trigger('click')
    await flushPromises()
    await w.find('[data-test="modal-confirm"]').trigger('click')
    await vi.advanceTimersByTimeAsync(3000)
    w.unmount()
    const n = f.mock.calls.length
    await vi.advanceTimersByTimeAsync(30_000)
    expect(f.mock.calls.length).toBe(n)
  })

  it('deletes only after the confirmation resolves true', async () => {
    const { w, f } = await mountView(stateFixture(), { 'DELETE /api/admin/lobbies/2': () => new Response(null, { status: 204 }) })
    notify.confirm.mockResolvedValueOnce(false)
    await w.findAll('[data-test="delete"]')[1]!.trigger('click')
    await flushPromises()
    expect(calls(f, 'DELETE /api/admin/lobbies/2')).toHaveLength(0)
    expect(notify.success).not.toHaveBeenCalled()
    await w.findAll('[data-test="delete"]')[1]!.trigger('click')
    await flushPromises()
    expect(notify.confirm).toHaveBeenLastCalledWith(expect.objectContaining({ danger: true, text: expect.stringContaining('Lobby 2') }))
    expect(notify.success).toHaveBeenCalledWith('Lobby eliminado')
    expect(calls(f, 'DELETE /api/admin/lobbies/2')).toHaveLength(1)
    expect(w.findAll('[data-test="lobby-row"]')).toHaveLength(2)
  })

  it('creates a lobby through the form', async () => {
    const { w, f } = await mountView(stateFixture(), { 'POST /api/admin/lobbies': () => jsonResponse(lobby(9, 4, { name: 'Nuevo' }), 201) })
    await w.find('[data-test="new"]').trigger('click')
    await w.find('[data-test="name"]').setValue('Nuevo')
    await w.find('form').trigger('submit')
    await flushPromises()
    expect(calls(f, 'POST /api/admin/lobbies')).toHaveLength(1)
    expect(w.find('[data-test="form-panel"]').exists()).toBe(false)
    expect(w.findAll('[data-test="lobby-row"]')).toHaveLength(4)
    expect(w.find('[data-test="pending-banner"]').exists()).toBe(true)
    expect(notify.success).toHaveBeenCalledWith('Lobby creado')
  })

  it('reorders with the arrow buttons and shows the error on rollback', async () => {
    const { w, f } = await mountView(stateFixture(), {
      'PUT /api/admin/lobbies/order': () => jsonResponse({ type: 'x', title: 'Err', status: 422, detail: 'Orden invalido' }, 422),
    })
    await w.findAll('[data-test="down"]')[0]!.trigger('click')
    await flushPromises()
    expect(JSON.parse(String((calls(f, 'PUT /api/admin/lobbies/order')[0]?.[1] as RequestInit).body))).toEqual({ ids: [2, 1, 3] })
    expect(w.find('[data-test="error"]').text()).toBe('Orden invalido')
    expect(w.findAll('[data-test="lobby-row"]')[0]!.text()).toContain('Lobby 1')
  })
})
