import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import SecurityBanner from '@/components/SecurityBanner.vue'
import { useAuthStore } from '@/stores/auth'
import { jsonResponse } from './fixtures'
import { notify, resetNotify } from './notifyMock'

vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())

const problem = (status: number, detail: string) => jsonResponse({ type: 'about:blank', title: 't', status, detail }, status)

function stub(status: { defaultAdminActive: boolean; sixserverAdminPasswordDefault: boolean } | Response, disable?: () => Response) {
  const f = vi.fn((url: string) => {
    if (url === '/api/admin/security') return Promise.resolve(status instanceof Response ? status : jsonResponse(status))
    if (url === '/api/admin/security/disable-default-admin') return Promise.resolve((disable ?? (() => jsonResponse({ defaultAdminActive: false })))())
    return Promise.resolve(problem(404, 'nope'))
  })
  vi.stubGlobal('fetch', f)
  return f
}

async function mountBanner(permissions: string[]) {
  const pinia = createPinia()
  setActivePinia(pinia)
  useAuthStore().user = { id: 1, name: 'a', isAdmin: false, roles: [], permissions }
  const w = mount(SecurityBanner, { global: { plugins: [pinia] } })
  await flushPromises()
  return w
}

beforeEach(() => {
  vi.unstubAllGlobals()
  resetNotify()
})

describe('SecurityBanner', () => {
  it('does not fetch or render without roles.manage', async () => {
    const f = stub({ defaultAdminActive: true, sixserverAdminPasswordDefault: true })
    const w = await mountBanner(['players.ban'])
    expect(f).not.toHaveBeenCalled()
    expect(w.find('[data-test="default-admin-alert"]').exists()).toBe(false)
  })

  it('fetches once when the session arrives after mount', async () => {
    const f = stub({ defaultAdminActive: true, sixserverAdminPasswordDefault: false })
    const w = await mountBanner([])
    expect(f).not.toHaveBeenCalled()
    useAuthStore().user = { id: 1, name: 'a', isAdmin: false, roles: [], permissions: ['roles.manage'] }
    await flushPromises()
    expect(f).toHaveBeenCalledTimes(1)
    expect(w.find('[data-test="default-admin-alert"]').exists()).toBe(true)
  })

  it('shows nothing when both flags are false', async () => {
    stub({ defaultAdminActive: false, sixserverAdminPasswordDefault: false })
    const w = await mountBanner(['roles.manage'])
    expect(w.find('.alert').exists()).toBe(false)
  })

  it('shows the danger alert and the docs warning', async () => {
    stub({ defaultAdminActive: true, sixserverAdminPasswordDefault: true })
    const w = await mountBanner(['roles.manage'])
    expect(w.get('[data-test="default-admin-alert"]').text()).toContain('La cuenta Admin sigue usando la contraseña por defecto (changeme)')
    const warn = w.get('[data-test="sixserver-alert"]')
    expect(warn.text()).toContain('evo-next/docs/deploy-vps.md')
    expect(warn.find('button').exists()).toBe(false)
  })

  it('tolerates a fetch error silently', async () => {
    stub(problem(500, 'boom'))
    const w = await mountBanner(['roles.manage'])
    expect(w.find('.alert').exists()).toBe(false)
  })

  it('cancelling the confirmation does not call the API', async () => {
    const f = stub({ defaultAdminActive: true, sixserverAdminPasswordDefault: false })
    notify.confirm.mockResolvedValue(false)
    const w = await mountBanner(['roles.manage'])
    await w.get('[data-test="disable-admin"]').trigger('click')
    await flushPromises()
    expect(notify.confirm).toHaveBeenCalledWith(expect.objectContaining({ danger: true }))
    expect(f.mock.calls.some((c) => c[0].endsWith('disable-default-admin'))).toBe(false)
    expect(w.find('[data-test="default-admin-alert"]').exists()).toBe(true)
  })

  it('confirming disables the account, toasts and hides the alert', async () => {
    const f = stub({ defaultAdminActive: true, sixserverAdminPasswordDefault: false })
    const w = await mountBanner(['roles.manage'])
    await w.get('[data-test="disable-admin"]').trigger('click')
    await flushPromises()
    const post = f.mock.calls.find((c) => c[0].endsWith('disable-default-admin'))
    expect(post).toBeDefined()
    expect(notify.success).toHaveBeenCalled()
    expect(w.find('[data-test="default-admin-alert"]').exists()).toBe(false)
  })

  it('shows the 409 detail inline and keeps the alert', async () => {
    stub({ defaultAdminActive: true, sixserverAdminPasswordDefault: false }, () => problem(409, 'No hay otro administrador'))
    const w = await mountBanner(['roles.manage'])
    await w.get('[data-test="disable-admin"]').trigger('click')
    await flushPromises()
    expect(w.get('[data-test="disable-error"]').text()).toBe('No hay otro administrador')
    expect(w.find('[data-test="default-admin-alert"]').exists()).toBe(true)
    expect(notify.success).not.toHaveBeenCalled()
  })
})
