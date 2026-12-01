import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory } from 'vue-router'
import { createAppRouter } from '@/router'
import { useAuthStore } from '@/stores/auth'

function setup(user: { id: number; name: string; isAdmin: boolean } | null) {
  setActivePinia(createPinia())
  const auth = useAuthStore()
  auth.fetchMe = async () => {
    auth.user = user
    auth.loaded = true
  }
  return createAppRouter(createMemoryHistory())
}

beforeEach(() => setActivePinia(createPinia()))

describe('router guards', () => {
  it('redirects unauthenticated users to /login with redirect query', async () => {
    const router = setup(null)
    await router.push('/matches')
    expect(router.currentRoute.value.path).toBe('/login')
    expect(router.currentRoute.value.query.redirect).toBe('/matches')
  })

  it('lets guests see /login and /register', async () => {
    const router = setup(null)
    await router.push('/register')
    expect(router.currentRoute.value.name).toBe('register')
  })

  it('sends authenticated users away from guest pages', async () => {
    const router = setup({ id: 1, name: 'a', isAdmin: false })
    await router.push('/login')
    expect(router.currentRoute.value.path).toBe('/')
  })

  it('blocks non-admins from admin routes', async () => {
    const router = setup({ id: 1, name: 'a', isAdmin: false })
    await router.push('/admin/tournaments')
    expect(router.currentRoute.value.path).toBe('/')
  })

  it('allows admins on admin routes', async () => {
    const router = setup({ id: 1, name: 'a', isAdmin: true })
    await router.push('/admin/tournaments')
    expect(router.currentRoute.value.path).toBe('/admin/tournaments')
  })

  it('guards /admin/tournaments/:id for non-admins and allows admins', async () => {
    let router = setup({ id: 1, name: 'a', isAdmin: false })
    await router.push('/admin/tournaments/5')
    expect(router.currentRoute.value.path).toBe('/')
    router = setup({ id: 1, name: 'a', isAdmin: true })
    await router.push('/admin/tournaments/5')
    expect(router.currentRoute.value.name).toBe('admin-tournament')
    expect(router.currentRoute.value.params.id).toBe('5')
    router = setup(null)
    await router.push('/admin/tournaments/5')
    expect(router.currentRoute.value.path).toBe('/login')
  })

  it('fetches the session only once', async () => {
    setActivePinia(createPinia())
    const auth = useAuthStore()
    let calls = 0
    auth.fetchMe = async () => {
      calls++
      auth.user = { id: 1, name: 'a', isAdmin: false }
      auth.loaded = true
    }
    const router = createAppRouter(createMemoryHistory())
    await router.push('/')
    await router.push('/matches')
    expect(calls).toBe(1)
  })

  it('renders 404 for unknown paths when authenticated', async () => {
    const router = setup({ id: 1, name: 'a', isAdmin: false })
    await router.push('/nope')
    expect(router.currentRoute.value.name).toBe('not-found')
  })

  it('guards /admin/patches for non-admins and guests, allows admins', async () => {
    let router = setup({ id: 1, name: 'a', isAdmin: false })
    await router.push('/admin/patches')
    expect(router.currentRoute.value.path).toBe('/')
    router = setup(null)
    await router.push('/admin/patches')
    expect(router.currentRoute.value.path).toBe('/login')
    router = setup({ id: 1, name: 'a', isAdmin: true })
    await router.push('/admin/patches')
    expect(router.currentRoute.value.name).toBe('admin-patches')
  })

  it('guards /admin/lobbies for non-admins and guests, allows admins', async () => {
    let router = setup({ id: 1, name: 'a', isAdmin: false })
    await router.push('/admin/lobbies')
    expect(router.currentRoute.value.path).toBe('/')
    router = setup(null)
    await router.push('/admin/lobbies')
    expect(router.currentRoute.value.path).toBe('/login')
    router = setup({ id: 1, name: 'a', isAdmin: true })
    await router.push('/admin/lobbies')
    expect(router.currentRoute.value.name).toBe('admin-lobbies')
  })

  it('guards /admin/branding for non-admins and guests, allows admins', async () => {
    let router = setup({ id: 1, name: 'a', isAdmin: false })
    await router.push('/admin/branding')
    expect(router.currentRoute.value.path).toBe('/')
    router = setup(null)
    await router.push('/admin/branding')
    expect(router.currentRoute.value.path).toBe('/login')
    router = setup({ id: 1, name: 'a', isAdmin: true })
    await router.push('/admin/branding')
    expect(router.currentRoute.value.name).toBe('admin-branding')
  })
})
