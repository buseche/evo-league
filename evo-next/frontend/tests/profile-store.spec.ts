import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useProfileStore } from '@/stores/profile'
import { jsonResponse } from './fixtures'
import { ownerProfile, publicProfile } from './profileFixtures'

const problem = (status: number, detail: string) => jsonResponse({ type: 'about:blank', title: 'x', status, detail }, status)
const update = { alias: 'a', message: '', nationality: '', country: '' }

beforeEach(() => {
  setActivePinia(createPinia())
  vi.unstubAllGlobals()
})

describe('profile store', () => {
  it('loadPublic stores the profile', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse(publicProfile())))
    const s = useProfileStore()
    await s.loadPublic(5)
    expect(s.publicProfile?.name).toBe('ike')
    expect(s.notFound).toBe(false)
  })

  it('loadPublic flags a 404 without a generic error', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(problem(404, 'player not found')))
    const s = useProfileStore()
    await s.loadPublic(99)
    expect(s.notFound).toBe(true)
    expect(s.publicProfile).toBeNull()
    expect(s.error).toBeNull()
  })

  it('loadPublic surfaces other failures and clears the previous profile', async () => {
    const f = vi.fn().mockResolvedValueOnce(jsonResponse(publicProfile())).mockResolvedValueOnce(problem(500, 'boom'))
    vi.stubGlobal('fetch', f)
    const s = useProfileStore()
    await s.loadPublic(5)
    await s.loadPublic(6)
    expect(s.publicProfile).toBeNull()
    expect(s.error).toBe('boom')
  })

  it('loadMe fetches the owner profile and the countries', async () => {
    const f = vi.fn().mockResolvedValueOnce(jsonResponse(ownerProfile())).mockResolvedValueOnce(jsonResponse(['Chile']))
    vi.stubGlobal('fetch', f)
    const s = useProfileStore()
    expect(await s.loadMe()).toBe(true)
    expect(s.me?.alias).toBe('Zizou')
    expect(s.countries).toEqual(['Chile'])
    expect(f.mock.calls.map((c) => c[0])).toEqual(['/api/me/profile', '/api/countries'])
  })

  it('save replaces the profile; a 422 keeps it and surfaces the backend message', async () => {
    const f = vi.fn().mockResolvedValueOnce(jsonResponse(ownerProfile({ alias: 'new' }))).mockResolvedValueOnce(problem(422, 'alias must not contain emoji'))
    vi.stubGlobal('fetch', f)
    const s = useProfileStore()
    expect(await s.save(update)).toBe(true)
    expect(s.me?.alias).toBe('new')
    expect(await s.save(update)).toBe(false)
    expect(s.saveError).toBe('alias must not contain emoji')
    expect(s.me?.alias).toBe('new')
  })

  it('uploadAvatar swaps in the cache-busted url and removeAvatar clears it', async () => {
    const f = vi.fn()
      .mockResolvedValueOnce(jsonResponse(ownerProfile()))
      .mockResolvedValueOnce(jsonResponse(['Chile']))
      .mockResolvedValueOnce(jsonResponse({ avatarUrl: '/api/me/avatar?v=abc' }))
      .mockResolvedValueOnce(new Response(null, { status: 204 }))
    vi.stubGlobal('fetch', f)
    const s = useProfileStore()
    await s.loadMe()
    expect(await s.uploadAvatar(new File([new Uint8Array(2)], 'a.png', { type: 'image/png' }))).toBe(true)
    expect(s.me?.avatarUrl).toBe('/api/me/avatar?v=abc')
    expect(await s.removeAvatar()).toBe(true)
    expect(s.me?.avatarUrl).toBeNull()
  })

  it('avatar failures land in avatarError (413 detail)', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(problem(413, 'avatar exceeds 512 KB')))
    const s = useProfileStore()
    expect(await s.uploadAvatar(new File([new Uint8Array(2)], 'a.png', { type: 'image/png' }))).toBe(false)
    expect(s.avatarError).toBe('avatar exceeds 512 KB')
  })

  it('loadTeams reads the member endpoint and reports failure quietly', async () => {
    const teams = [{ index: 0, name: 'Alpha', abbr: 'ALP' }]
    const f = vi.fn().mockResolvedValueOnce(jsonResponse(teams)).mockResolvedValueOnce(problem(500, 'boom'))
    vi.stubGlobal('fetch', f)
    const s = useProfileStore()
    await s.loadTeams()
    expect(f.mock.calls[0]?.[0]).toBe('/api/teams')
    expect(s.teams).toEqual(teams)
    await s.loadTeams()
    expect(s.teams).toEqual([])
  })

  it('loadMe clears the previous owner data and stale errors before fetching', async () => {
    const f = vi.fn()
      .mockResolvedValueOnce(jsonResponse(ownerProfile({ alias: 'first' })))
      .mockResolvedValueOnce(jsonResponse([]))
      .mockResolvedValueOnce(problem(500, 'boom'))
      .mockResolvedValueOnce(jsonResponse([]))
    vi.stubGlobal('fetch', f)
    const s = useProfileStore()
    await s.loadMe()
    s.saveError = 'old'
    s.avatarError = 'old'
    expect(await s.loadMe()).toBe(false)
    expect(s.me).toBeNull()
    expect(s.saveError).toBeNull()
    expect(s.avatarError).toBeNull()
  })

  it('loadPublic ignores a response whose id is no longer the requested one', async () => {
    let release: (r: Response) => void = () => {}
    const slow = new Promise<Response>((r) => { release = r })
    const f = vi.fn().mockReturnValueOnce(slow).mockResolvedValueOnce(jsonResponse(publicProfile({ id: 6, name: 'second' })))
    vi.stubGlobal('fetch', f)
    const s = useProfileStore()
    const first = s.loadPublic(5)
    await s.loadPublic(6)
    release(jsonResponse(publicProfile({ id: 5, name: 'first' })))
    await first
    expect(s.publicProfile?.name).toBe('second')
    expect(s.loading).toBe(false)
  })

  it('reset drops owner data, lists and errors', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValueOnce(jsonResponse(ownerProfile())).mockResolvedValueOnce(jsonResponse(['Chile'])))
    const s = useProfileStore()
    await s.loadMe()
    s.teams = [{ index: 1, name: 'A', abbr: 'A' }]
    s.error = 'e'
    s.saveError = 'e'
    s.avatarError = 'e'
    s.reset()
    expect([s.me, s.publicProfile, s.error, s.saveError, s.avatarError]).toEqual([null, null, null, null, null])
    expect([s.countries, s.teams]).toEqual([[], []])
  })

  it('changeSerial stores the returned profile and shows the new serial', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse(ownerProfile({ serial: 'AAAA-BBBB-CCCC-DDDD-EEEE' }))))
    const s = useProfileStore()
    s.me = ownerProfile({ serial: null })
    expect(await s.changeSerial({ serial: 'AAAA-BBBB', password: 'pw' })).toBe(true)
    expect(s.me?.serial).toBe('AAAA-BBBB-CCCC-DDDD-EEEE')
    expect(s.serialError).toBeNull()
  })

  it('changeSerial exposes the server detail and leaves the profile untouched on failure', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(problem(403, 'current password is incorrect')))
    const s = useProfileStore()
    s.me = ownerProfile({ serial: null })
    expect(await s.changeSerial({ serial: 'AAAA-BBBB', password: 'bad' })).toBe(false)
    expect(s.serialError).toBe('current password is incorrect')
    expect(s.me?.serial).toBeNull()
    expect(s.serialBusy).toBe(false)
  })
})
