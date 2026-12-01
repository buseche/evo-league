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

async function mountWith(component: object, branding: unknown, isAdmin = false) {
  stubFetch(branding)
  const pinia = createPinia()
  setActivePinia(pinia)
  useAuthStore().user = { id: 1, name: 'a', isAdmin }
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

describe('AdminLayout sidebar', () => {
  it('shows the Marca entry only to admins', async () => {
    const admin = await mountWith(AdminLayout, noLogo, true)
    expect(admin.findAll('a').some((a) => a.attributes('href') === '/admin/branding' && a.text() === 'Marca')).toBe(true)
    const user = await mountWith(AdminLayout, noLogo, false)
    expect(user.findAll('a').some((a) => a.attributes('href') === '/admin/branding')).toBe(false)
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
