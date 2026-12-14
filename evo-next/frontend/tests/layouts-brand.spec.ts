import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import AdminLayout from '@/layouts/AdminLayout.vue'
import GuestLayout from '@/layouts/GuestLayout.vue'
import App from '@/App.vue'
import { useBrandingStore } from '@/stores/branding'
import { useAuthStore } from '@/stores/auth'
import { jsonResponse } from './fixtures'

function stubFetch(branding: unknown) {
  const f = vi.fn((url: string) => {
    if (url === '/api/branding') return Promise.resolve(jsonResponse(branding))
    return Promise.resolve(jsonResponse({ onlineUsers: 0, maintenance: false, season: 1 }))
  })
  vi.stubGlobal('fetch', f)
  return f
}

async function mountWith(component: object, branding: unknown, permissions: string[] = []) {
  stubFetch(branding)
  const pinia = createPinia()
  setActivePinia(pinia)
  useAuthStore().user = { id: 1, name: 'a', isAdmin: false, roles: [], permissions }
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/', component: { template: '<div />' }, meta: { layout: 'guest' } }] })
  await router.push('/')
  await router.isReady()
  const w = mount(component, { global: { plugins: [pinia, router] } })
  await useBrandingStore().load()
  await flushPromises()
  return w
}

beforeEach(() => vi.unstubAllGlobals())
afterEach(() => vi.unstubAllGlobals())

const withLogo = { siteName: 'Mi Liga', hasLogo: true, logoVersion: 'v7' }
const noLogo = { siteName: 'Mi Liga', hasLogo: false, logoVersion: null }

describe.each([
  ['AdminLayout', AdminLayout],
  ['GuestLayout', GuestLayout],
])('%s brand', (_n, layout) => {
  it('shows the cache-busted logo with the site name as alt and no text', async () => {
    const w = await mountWith(layout, withLogo)
    const img = w.find('[data-test="brand-logo"]')
    expect(img.attributes('src')).toBe('/api/branding/logo?v=v7')
    expect(img.attributes('alt')).toBe('Mi Liga')
    expect(w.find('[data-test="brand-text"]').exists()).toBe(false)
  })

  it('falls back to the site name text', async () => {
    const w = await mountWith(layout, noLogo)
    expect(w.find('[data-test="brand-logo"]').exists()).toBe(false)
    expect(w.find('[data-test="brand-text"]').text()).toBe('Mi Liga')
  })

  it('renders the footer credits', async () => {
    const w = await mountWith(layout, noLogo)
    expect(w.find('[data-test="link-bucketcode"]').exists()).toBe(true)
    expect(w.find('[data-test="link-ikec"]').exists()).toBe(true)
  })
})

describe('AdminLayout guide link', () => {
  it('links "Cómo jugar" for every signed-in user', async () => {
    const w = await mountWith(AdminLayout, noLogo, [])
    const link = w.findAll('a').find((a) => a.text().includes('Cómo jugar'))
    expect(link?.attributes('href')).toBe('/guide')
  })
})

describe('AdminLayout sidebar', () => {
  const ALL = ['tournaments.manage', 'patches.manage', 'lobbies.manage', 'server.restart', 'branding.manage', 'guide.manage', 'players.approve', 'players.ban', 'roles.manage']
  const hrefs = (w: Awaited<ReturnType<typeof mountWith>>) => w.findAll('a').map((a) => a.attributes('href'))
  const ADMIN_HREFS = ['/admin/tournaments', '/admin/patches', '/admin/lobbies', '/admin/branding', '/admin/guide', '/admin/members', '/admin/roles', '/admin/audit']

  it('shows every entry and the section header with all permissions', async () => {
    const w = await mountWith(AdminLayout, noLogo, ALL)
    for (const h of ADMIN_HREFS) expect(hrefs(w)).toContain(h)
    expect(w.find('[data-test="admin-header"]').exists()).toBe(true)
    expect(w.findAll('a').some((a) => a.attributes('href') === '/admin/branding' && a.text() === 'Marca')).toBe(true)
  })

  it('hides the whole Admin section without permissions', async () => {
    const w = await mountWith(AdminLayout, noLogo, [])
    expect(hrefs(w).filter((h) => h?.startsWith('/admin'))).toEqual([])
    expect(w.find('[data-test="admin-header"]').exists()).toBe(false)
  })

  it.each([
    [['branding.manage'], ['/admin/branding']],
    [['guide.manage'], ['/admin/guide']],
    [['players.ban'], ['/admin/members']],
    [['players.approve', 'players.ban'], ['/admin/members']],
    [['roles.manage'], ['/admin/roles', '/admin/audit']],
    [['tournaments.manage', 'lobbies.manage'], ['/admin/tournaments', '/admin/lobbies']],
    [['server.restart'], []],
  ])('permissions %j show exactly %j', async (perms, expected) => {
    const w = await mountWith(AdminLayout, noLogo, perms)
    expect(hrefs(w).filter((h) => h?.startsWith('/admin'))).toEqual(expected)
    expect(w.find('[data-test="admin-header"]').exists()).toBe(expected.length > 0)
  })
})

describe('AdminLayout pending badge', () => {
  function stubCounts(pending: number | 'error') {
    const f = vi.fn((url: string) => {
      if (url === '/api/admin/members/counts') {
        return Promise.resolve(pending === 'error' ? new Response(null, { status: 500 }) : jsonResponse({ pending, active: 3, banned: 0, rejected: 0 }))
      }
      if (url === '/api/branding') return Promise.resolve(jsonResponse(noLogo))
      return Promise.resolve(jsonResponse({ onlineUsers: 0, maintenance: false, season: 1 }))
    })
    vi.stubGlobal('fetch', f)
    return f
  }
  async function mountAs(permissions: string[]) {
    const pinia = createPinia()
    setActivePinia(pinia)
    useAuthStore().user = { id: 1, name: 'a', isAdmin: false, roles: [], permissions }
    const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/', component: { template: '<div />' } }] })
    await router.push('/')
    const w = mount(AdminLayout, { global: { plugins: [pinia, router] } })
    await flushPromises()
    return w
  }

  it('shows the pending count to approvers and polls every 60 s', async () => {
    const f = stubCounts(4)
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] })
    const w = await mountAs(['players.approve'])
    expect(w.find('[data-test="pending-badge"]').text()).toBe('4')
    const n = f.mock.calls.filter((c) => c[0] === '/api/admin/members/counts').length
    await vi.advanceTimersByTimeAsync(60_000)
    expect(f.mock.calls.filter((c) => c[0] === '/api/admin/members/counts').length).toBe(n + 1)
    vi.useRealTimers()
    w.unmount()
  })

  it('does not fetch counts nor show the badge without players.approve', async () => {
    const f = stubCounts(4)
    const w = await mountAs(['players.ban'])
    expect(f.mock.calls.some((c) => c[0] === '/api/admin/members/counts')).toBe(false)
    expect(w.find('[data-test="pending-badge"]').exists()).toBe(false)
  })

  it('hides the badge at zero and tolerates errors silently', async () => {
    stubCounts(0)
    expect((await mountAs(['players.approve'])).find('[data-test="pending-badge"]').exists()).toBe(false)
    stubCounts('error')
    const w = await mountAs(['players.approve'])
    expect(w.find('[data-test="pending-badge"]').exists()).toBe(false)
  })
})

describe('App', () => {
  it('loads branding on mount and sets the document title', async () => {
    const f = stubFetch(noLogo)
    const pinia = createPinia()
    setActivePinia(pinia)
    const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/', component: { template: '<div />' }, meta: { layout: 'guest' } }] })
    await router.push('/')
    mount(App, { global: { plugins: [pinia, router] } })
    await flushPromises()
    expect(f.mock.calls.some((c) => c[0] === '/api/branding')).toBe(true)
    expect(document.title).toBe('Mi Liga')
  })
})

describe('AdminLayout menu', () => {
  it('links "Mi perfil" for every signed-in user', async () => {
    const w = await mountWith(AdminLayout, noLogo)
    const link = w.findAll('a').find((a) => a.text().includes('Mi perfil'))
    expect(link?.attributes('href')).toBe('/me/profile')
  })
})
