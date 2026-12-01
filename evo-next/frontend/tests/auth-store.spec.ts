import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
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

const user = { id: 1, name: 'ike', isAdmin: false }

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

  it('register posts and stores the user', async () => {
    const f = respond(200, { ok: true, data: user })
    const s = useAuthStore()
    await s.register({ name: 'ike', password: 'secret123', serial: 'A'.repeat(20) })
    expect(f.mock.calls[0]?.[0]).toBe('/api/auth/register')
    expect(s.user).toEqual(user)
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
