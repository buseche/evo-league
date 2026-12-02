import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useProfileStore } from '@/stores/profile'
import { useAuthStore } from '@/stores/auth'

function respond(status: number, body: unknown) {
  const fn = vi.fn().mockResolvedValue(
    new Response(JSON.stringify(body), {
      status,
      headers: { 'Content-Type': status >= 400 ? 'application/problem+json' : 'application/json' },
    }),
  )
  vi.stubGlobal('fetch', fn)
  return fn
}

const user = { id: 1, name: 'ike', isAdmin: false, roles: [] as string[], permissions: [] as string[] }

beforeEach(() => {
  setActivePinia(createPinia())
  vi.unstubAllGlobals()
})

describe('auth store', () => {
  it('fetchMe stores the user on 200', async () => {
    respond(200, { ok: true, data: user })
    const s = useAuthStore()
    await s.fetchMe()
    expect(s.user).toEqual(user)
    expect(s.loaded).toBe(true)
  })

  it('fetchMe clears the user on 401', async () => {
    respond(401, { type: 'x', title: 'Unauthorized', status: 401, detail: 'no' })
    const s = useAuthStore()
    s.user = user
    await s.fetchMe()
    expect(s.user).toBeNull()
    expect(s.loaded).toBe(true)
  })

  it('login posts credentials and stores the user', async () => {
    const f = respond(200, { ok: true, data: user })
    const s = useAuthStore()
    await s.login('ike', 'secret123')
    expect(f.mock.calls[0]?.[0]).toBe('/api/auth/login')
    expect(JSON.parse((f.mock.calls[0]?.[1] as RequestInit).body as string)).toEqual({
      name: 'ike',
      password: 'secret123',
    })
    expect(s.user).toEqual(user)
  })

  it('login failure propagates ApiError and keeps user null', async () => {
    respond(401, { type: 'x', title: 'Unauthorized', status: 401, detail: 'bad credentials' })
    const s = useAuthStore()
    await expect(s.login('a', 'b')).rejects.toMatchObject({ detail: 'bad credentials' })
    expect(s.user).toBeNull()
  })

  it('register of an approved account posts then loads the session user', async () => {
    const f = vi
      .fn()
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ ok: true, data: { id: 1, name: 'ike', approved: true } }), {
          status: 201,
          headers: { 'Content-Type': 'application/json' },
        }),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ ok: true, data: user }), {
          status: 200,
          headers: { 'Content-Type': 'application/json' },
        }),
      )
    vi.stubGlobal('fetch', f)
    const s = useAuthStore()
    const result = await s.register({ name: 'ike', password: 'secret123', serial: 'A'.repeat(20) })
    expect(f.mock.calls[0]?.[0]).toBe('/api/auth/register')
    expect(f.mock.calls[1]?.[0]).toBe('/api/auth/me')
    expect(result).toEqual({ id: 1, name: 'ike', approved: true })
    expect(s.user).toEqual(user)
  })

  it('register of a pending account resolves with approved:false and keeps user null', async () => {
    const f = vi
      .fn()
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ ok: true, data: { id: 2, name: 'new', approved: false } }), {
          status: 201,
          headers: { 'Content-Type': 'application/json' },
        }),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ type: 'x', title: 'Unauthorized', status: 401 }), {
          status: 401,
          headers: { 'Content-Type': 'application/problem+json' },
        }),
      )
    vi.stubGlobal('fetch', f)
    const s = useAuthStore()
    const result = await s.register({ name: 'new', password: 'secret123', serial: 'A'.repeat(20) })
    expect(result.approved).toBe(false)
    expect(s.user).toBeNull()
  })

  it('logout clears the user', async () => {
    const f = respond(200, { ok: true, data: null })
    const s = useAuthStore()
    s.user = user
    await s.logout()
    expect(f.mock.calls[0]?.[0]).toBe('/api/auth/logout')
    expect(s.user).toBeNull()
  })
})

describe('auth store and profile data', () => {
  const owned = { ...user }
  const dirty = () => {
    const p = useProfileStore()
    p.countries = ['Chile']
    p.error = 'x'
    return p
  }

  it('logout resets the profile store', async () => {
    respond(200, { ok: true, data: null })
    const s = useAuthStore()
    s.user = owned
    const p = dirty()
    await s.logout()
    expect(p.countries).toEqual([])
    expect(p.error).toBeNull()
  })

  it('a 401 on any call resets the profile store', async () => {
    respond(401, { type: 'about:blank', title: 'Unauthorized', status: 401 })
    const s = useAuthStore()
    s.user = owned
    const p = dirty()
    await s.fetchMe()
    expect(p.countries).toEqual([])
  })
})

describe('auth store permissions', () => {
  const mod = { ...user, roles: ['moderator'], permissions: ['players.approve', 'players.ban'] }

  it('can() reflects the permissions of the session user', async () => {
    respond(200, { ok: true, data: mod })
    const s = useAuthStore()
    expect(s.can('players.ban')).toBe(false)
    await s.fetchMe()
    expect(s.can('players.ban')).toBe(true)
    expect(s.can('roles.manage')).toBe(false)
  })

  it('canAny() accepts a single permission or any-of list', () => {
    const s = useAuthStore()
    s.user = mod
    expect(s.canAny('players.approve')).toBe(true)
    expect(s.canAny(['roles.manage', 'players.ban'])).toBe(true)
    expect(s.canAny(['roles.manage', 'branding.manage'])).toBe(false)
  })

  it('hasAnyAdminPermission is true with at least one permission', () => {
    const s = useAuthStore()
    expect(s.hasAnyAdminPermission).toBe(false)
    s.user = user
    expect(s.hasAnyAdminPermission).toBe(false)
    s.user = { ...user, permissions: ['server.restart'] }
    expect(s.hasAnyAdminPermission).toBe(true)
  })

  it('drops permissions on logout', async () => {
    respond(200, { ok: true, data: null })
    const s = useAuthStore()
    s.user = mod
    await s.logout()
    expect(s.can('players.ban')).toBe(false)
  })
})
