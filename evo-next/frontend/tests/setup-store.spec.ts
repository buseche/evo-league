import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useSetupStore } from '@/stores/setup'
import { jsonResponse } from './fixtures'

const problem = (status: number, detail: string) => jsonResponse({ type: 'about:blank', title: 't', status, detail }, status)
const checksBody = { checks: [{ key: 'db', label: 'BD', status: 'ok', detail: 'ok' }], canContinue: true }

function route(map: Record<string, () => Response>) {
  const f = vi.fn<(url: string, init?: RequestInit) => Promise<Response>>((url) => Promise.resolve((map[url] ?? (() => problem(404, 'nope')))()))
  vi.stubGlobal('fetch', f)
  return f
}

beforeEach(() => {
  setActivePinia(createPinia())
  localStorage.clear()
  sessionStorage.clear()
})
afterEach(() => vi.unstubAllGlobals())

describe('setup store', () => {
  it('loadStatus stores required and marks loaded', async () => {
    route({ '/api/setup/status': () => jsonResponse({ required: true }) })
    const s = useSetupStore()
    expect(s.required).toBeNull()
    await s.loadStatus()
    expect(s.required).toBe(true)
    expect(s.loaded).toBe(true)
  })

  it('loadStatus failure is treated as not required', async () => {
    route({ '/api/setup/status': () => problem(500, 'boom') })
    const s = useSetupStore()
    await s.loadStatus()
    expect(s.required).toBe(false)
    expect(s.loaded).toBe(true)
  })

  it('verifyToken normalizes, keeps the token in memory and returns true', async () => {
    const f = route({ '/api/setup/verify': () => jsonResponse({ ok: true }) })
    const s = useSetupStore()
    expect(await s.verifyToken('  ab12cd  ')).toBe(true)
    expect(JSON.parse((f.mock.calls[0]?.[1] as RequestInit).body as string)).toEqual({ token: 'AB12CD' })
    expect(s.token).toBe('AB12CD')
  })

  it.each([[401, 'Token invalido'], [429, 'Demasiados intentos']])('verifyToken %i sets error and no token', async (status, detail) => {
    route({ '/api/setup/verify': () => problem(status, detail) })
    const s = useSetupStore()
    expect(await s.verifyToken('X')).toBe(false)
    expect(s.error).toBe(detail)
    expect(s.errorStatus).toBe(status)
    expect(s.token).toBe('')
  })

  it('loadChecks sends the token header and stores the result', async () => {
    const f = route({ '/api/setup/verify': () => jsonResponse({ ok: true }), '/api/setup/checks': () => jsonResponse(checksBody) })
    const s = useSetupStore()
    await s.verifyToken('T1')
    await s.loadChecks()
    const init = f.mock.calls[1]?.[1] as RequestInit
    expect((init.headers as Record<string, string>)['X-Setup-Token']).toBe('T1')
    expect(s.checks).toHaveLength(1)
    expect(s.canContinue).toBe(true)
  })

  it('loadChecks failure blocks continue and exposes the error', async () => {
    route({ '/api/setup/checks': () => problem(401, 'Token invalido') })
    const s = useSetupStore()
    s.canContinue = true
    await s.loadChecks()
    expect(s.canContinue).toBe(false)
    expect(s.error).toBe('Token invalido')
  })

  it('complete posts the token, clears it and flips required off', async () => {
    const f = route({
      '/api/setup/verify': () => jsonResponse({ ok: true }),
      '/api/setup/complete': () => jsonResponse({ id: 1, name: 'root', roles: ['superadmin'], permissions: [] }, 201),
    })
    const s = useSetupStore()
    s.required = true
    await s.verifyToken('T1')
    expect(await s.complete({ name: 'root', password: 'pw' })).toBe(true)
    expect(JSON.parse((f.mock.calls[1]?.[1] as RequestInit).body as string)).toEqual({ token: 'T1', name: 'root', password: 'pw' })
    expect(s.token).toBe('')
    expect(s.required).toBe(false)
  })

  it('complete failure keeps the token and reports the status', async () => {
    route({
      '/api/setup/verify': () => jsonResponse({ ok: true }),
      '/api/setup/complete': () => problem(409, 'El nombre ya existe'),
    })
    const s = useSetupStore()
    await s.verifyToken('T1')
    expect(await s.complete({ name: 'root', password: 'pw', serial: 'S' })).toBe(false)
    expect(s.errorStatus).toBe(409)
    expect(s.token).toBe('T1')
    expect(s.required).toBeNull()
  })

  it('never writes the token to web storage', async () => {
    route({ '/api/setup/verify': () => jsonResponse({ ok: true }), '/api/setup/checks': () => jsonResponse(checksBody) })
    const setItem = vi.spyOn(Storage.prototype, 'setItem')
    const s = useSetupStore()
    await s.verifyToken('SECRET1')
    await s.loadChecks()
    expect(setItem).not.toHaveBeenCalled()
    expect(localStorage.length).toBe(0)
    expect(sessionStorage.length).toBe(0)
    setItem.mockRestore()
  })
})
