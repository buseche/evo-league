import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory } from 'vue-router'
import { createAppRouter } from '@/router'
import { useAuthStore } from '@/stores/auth'

const sessionUser = (permissions: string[], isAdmin = false) => ({ id: 1, name: 'a', isAdmin, roles: [] as string[], permissions })

function setup(user: ReturnType<typeof sessionUser> | null) {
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
    const router = setup(sessionUser([]))
    await router.push('/login')
    expect(router.currentRoute.value.path).toBe('/')
  })

  describe('permission matrix', () => {
    const ALL = ['tournaments.manage', 'patches.manage', 'lobbies.manage', 'server.restart', 'branding.manage', 'players.approve', 'players.ban', 'roles.manage']
    const routes: Array<[string, string, string[]]> = [
      ['/admin/tournaments', 'admin-tournaments', ['tournaments.manage']],
      ['/admin/tournaments/5', 'admin-tournament', ['tournaments.manage']],
      ['/admin/patches', 'admin-patches', ['patches.manage']],
      ['/admin/lobbies', 'admin-lobbies', ['lobbies.manage']],
      ['/admin/branding', 'admin-branding', ['branding.manage']],
      ['/admin/members', 'admin-members', ['players.approve', 'players.ban']],
      ['/admin/roles', 'admin-roles', ['roles.manage']],
      ['/admin/audit', 'admin-audit', ['roles.manage']],
    ]

    it.each(routes)('%s: guests go to /login', async (path) => {
      const router = setup(null)
      await router.push(path)
      expect(router.currentRoute.value.path).toBe('/login')
      expect(router.currentRoute.value.query.redirect).toBe(path)
    })

    it.each(routes)('%s: no permissions go home, legacy isAdmin alone is not enough', async (path) => {
      for (const user of [sessionUser([]), sessionUser([], true)]) {
        const router = setup(user)
        await router.push(path)
        expect(router.currentRoute.value.path).toBe('/')
      }
    })

    it.each(routes)('%s: allowed with any required permission, denied with the rest', async (path, name, required) => {
      for (const key of required) {
        const router = setup(sessionUser([key]))
        await router.push(path)
        expect(router.currentRoute.value.name).toBe(name)
      }
      const others = ALL.filter((k) => !required.includes(k))
      const router = setup(sessionUser(others))
      await router.push(path)
      expect(router.currentRoute.value.path).toBe('/')
    })

    it('passes route params through on guarded routes', async () => {
      const router = setup(sessionUser(['tournaments.manage']))
      await router.push('/admin/tournaments/5')
      expect(router.currentRoute.value.params.id).toBe('5')
    })

    it('a moderator (approve+ban) cannot reach roles or lobbies', async () => {
      const mod = sessionUser(['players.approve', 'players.ban'])
      for (const path of ['/admin/roles', '/admin/audit', '/admin/lobbies']) {
        const router = setup(mod)
        await router.push(path)
        expect(router.currentRoute.value.path).toBe('/')
      }
    })
  })

  it('fetches the session only once', async () => {
    setActivePinia(createPinia())
    const auth = useAuthStore()
    let calls = 0
    auth.fetchMe = async () => {
      calls++
      auth.user = sessionUser([])
      auth.loaded = true
    }
    const router = createAppRouter(createMemoryHistory())
    await router.push('/')
    await router.push('/matches')
    expect(calls).toBe(1)
  })

  it('renders 404 for unknown paths when authenticated', async () => {
    const router = setup(sessionUser([]))
    await router.push('/nope')
    expect(router.currentRoute.value.name).toBe('not-found')
  })
})
