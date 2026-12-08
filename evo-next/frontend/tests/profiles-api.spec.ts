import { beforeEach, describe, expect, it, vi } from 'vitest'
import * as api from '@/api/profiles'
import { jsonResponse } from './fixtures'

beforeEach(() => vi.unstubAllGlobals())

describe('profiles api', () => {
  it('reads the public profile and countries from their endpoints', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse([]))
    vi.stubGlobal('fetch', f)
    await api.fetchPublicProfile(5)
    await api.fetchCountries()
    await api.fetchMyProfile()
    expect(f.mock.calls.map((c) => c[0])).toEqual(['/api/players/5', '/api/countries', '/api/me/profile'])
  })

  it('PUTs the profile as JSON', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse({}))
    vi.stubGlobal('fetch', f)
    await api.updateMyProfile({ alias: 'a', message: '', nationality: '', country: '' })
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'PUT', body: JSON.stringify({ alias: 'a', message: '', nationality: '', country: '' }) })
  })

  it('uploads the avatar as the raw file and deletes it', async () => {
    const f = vi.fn().mockResolvedValueOnce(jsonResponse({ avatarUrl: '/api/me/avatar?v=x' })).mockResolvedValueOnce(new Response(null, { status: 204 }))
    vi.stubGlobal('fetch', f)
    const file = new File([new Uint8Array(3)], 'a.png', { type: 'image/png' })
    expect(await api.uploadAvatar(file)).toEqual({ avatarUrl: '/api/me/avatar?v=x' })
    expect(f.mock.calls[0]?.[0]).toBe('/api/me/avatar')
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'PUT', body: file })
    await api.deleteAvatar()
    expect(f.mock.calls[1]?.[1]).toMatchObject({ method: 'DELETE' })
  })

  it('PUTs the serial and password to /api/me/serial', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse({}))
    vi.stubGlobal('fetch', f)
    await api.changeSerial({ serial: 'AAAA-BBBB', password: 'pw' })
    expect(f.mock.calls[0]?.[0]).toBe('/api/me/serial')
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'PUT', body: JSON.stringify({ serial: 'AAAA-BBBB', password: 'pw' }) })
  })
})
