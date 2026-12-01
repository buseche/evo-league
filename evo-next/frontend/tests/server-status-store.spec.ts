import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useServerStatusStore } from '@/stores/serverStatus'
import { jsonResponse, serverStatusFixture } from './fixtures'

beforeEach(() => {
  setActivePinia(createPinia())
  vi.unstubAllGlobals()
})

describe('server status store', () => {
  it('stores the status and timestamp on success', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse(serverStatusFixture))
    vi.stubGlobal('fetch', f)
    const s = useServerStatusStore()
    await s.fetchStatus()
    expect(f.mock.calls[0]?.[0]).toBe('/api/server/status')
    expect(s.status).toEqual(serverStatusFixture)
    expect(s.error).toBe(false)
    expect(s.loading).toBe(false)
    expect(s.lastFetched).not.toBeNull()
  })

  it('keeps the previous value and flags the error on failure', async () => {
    const f = vi
      .fn()
      .mockResolvedValueOnce(jsonResponse(serverStatusFixture))
      .mockRejectedValueOnce(new Error('down'))
    vi.stubGlobal('fetch', f)
    const s = useServerStatusStore()
    await s.fetchStatus()
    const fetched = s.lastFetched
    await s.fetchStatus()
    expect(s.status).toEqual(serverStatusFixture)
    expect(s.error).toBe(true)
    expect(s.lastFetched).toBe(fetched)
    expect(s.loading).toBe(false)
  })

  it('clears the error flag after a later success', async () => {
    const f = vi.fn().mockRejectedValueOnce(new Error('down')).mockResolvedValueOnce(jsonResponse(serverStatusFixture))
    vi.stubGlobal('fetch', f)
    const s = useServerStatusStore()
    await s.fetchStatus()
    expect(s.status).toBeNull()
    expect(s.error).toBe(true)
    await s.fetchStatus()
    expect(s.error).toBe(false)
  })

  it('exposes the maintenance flag', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse({ ...serverStatusFixture, maintenance: true })))
    const s = useServerStatusStore()
    await s.fetchStatus()
    expect(s.status?.maintenance).toBe(true)
  })
})
