import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory } from 'vue-router'
import { createAppRouter } from '@/router'
import { useAuthStore } from '@/stores/auth'
import { useSetupStore } from '@/stores/setup'

const sessionUser = (permissions: string[], isAdmin = false) => ({ id: 1, name: 'a', isAdmin, roles: [] as string[], permissions })

function setup(user: ReturnType<typeof sessionUser> | null, required: boolean | 'fail' = false) {
  setActivePinia(createPinia())
  const auth = useAuthStore()
  const setupStore = useSetupStore()
  setupStore.loadStatus = async () => {
    setupStore.required = required === 'fail' ? false : required
    setupStore.loaded = true
  }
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

  describe('profile routes', () => {
    it.each([['/me/profile', 'my-profile'], ['/players/5', 'player-profile']])('%s needs a session but no permission', async (path, name) => {
      const guest = setup(null)
      await guest.push(path)
      expect(guest.currentRoute.value.path).toBe('/login')
      const member = setup(sessionUser([]))
      await member.push(path)
      expect(member.currentRoute.value.name).toBe(name)
    })
  })

  describe('permission matrix', () => {
    const ALL = ['tournaments.manage', 'patches.manage', 'lobbies.manage', 'server.restart', 'branding.manage', 'guide.manage', 'players.approve', 'players.ban', 'roles.manage']
    const routes: Array<[string, string, string[]]> = [
      ['/admin/tournaments', 'admin-tournaments', ['tournaments.manage']],
      ['/admin/tournaments/5', 'admin-tournament', ['tournaments.manage']],
      ['/admin/patches', 'admin-patches', ['patches.manage']],
      ['/admin/lobbies', 'admin-lobbies', ['lobbies.manage']],
      ['/admin/branding', 'admin-branding', ['branding.manage']],
      ['/admin/guide', 'admin-guide', ['guide.manage']],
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

  describe('setup guard matrix', () => {
    it.each(['/', '/login', '/register', '/matches', '/admin/roles', '/nope'])('required: %s redirects to /setup', async (path) => {
      const router = setup(null, true)
      await router.push(path)
      expect(router.currentRoute.value.path).toBe('/setup')
    })

    it('required: /setup is reachable and does not need the session', async () => {
      const router = setup(null, true)
      await router.push('/setup')
      expect(router.currentRoute.value.name).toBe('setup')
    })

    it('required: even an authenticated user is sent to /setup', async () => {
      const router = setup(sessionUser(['roles.manage']), true)
      await router.push('/')
      expect(router.currentRoute.value.path).toBe('/setup')
    })

    it('not required: /setup goes to /login for guests', async () => {
      const router = setup(null, false)
      await router.push('/setup')
      expect(router.currentRoute.value.path).toBe('/login')
    })

    it('not required: /setup goes home when authenticated', async () => {
      const router = setup(sessionUser([]), false)
      await router.push('/setup')
      expect(router.currentRoute.value.path).toBe('/')
    })

    it('status failure behaves as not required and never traps the user', async () => {
      const router = setup(null, 'fail')
      await router.push('/matches')
      expect(router.currentRoute.value.path).toBe('/login')
    })

    it('loads the status only once across navigations', async () => {
      setActivePinia(createPinia())
      const store = useSetupStore()
      let calls = 0
      store.loadStatus = async () => {
        calls++
        store.required = false
        store.loaded = true
      }
      const auth = useAuthStore()
      auth.fetchMe = async () => {
        auth.user = null
        auth.loaded = true
      }
      const router = createAppRouter(createMemoryHistory())
      await router.push('/login')
      await router.push('/register')
      expect(calls).toBe(1)
    })
  })

  it('fetches the session only once', async () => {
    setActivePinia(createPinia())
    const auth = useAuthStore()
    const setupStore = useSetupStore()
    setupStore.loaded = true
    setupStore.required = false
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
