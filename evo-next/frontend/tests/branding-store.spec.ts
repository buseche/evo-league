import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useBrandingStore } from '@/stores/branding'
import { jsonResponse } from './fixtures'

const problem = (status: number, detail: string) => jsonResponse({ type: 'about:blank', title: 'x', status, detail }, status)

beforeEach(() => {
  setActivePinia(createPinia())
  vi.unstubAllGlobals()
})

describe('branding store', () => {
  it('load applies the public branding', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse({ siteName: 'Mi Liga', hasLogo: true, logoVersion: 'v1' }))
    vi.stubGlobal('fetch', f)
    const s = useBrandingStore()
    await s.load()
    expect(f.mock.calls[0]?.[0]).toBe('/api/branding')
    expect(s).toMatchObject({ siteName: 'Mi Liga', hasLogo: true, logoVersion: 'v1', loaded: true, loading: false })
    expect(s.logoUrl).toBe('/api/branding/logo?v=v1')
  })

  it('load failure keeps the default name and still marks loaded', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('down')))
    const s = useBrandingStore()
    await s.load()
    expect(s.siteName).toBe('evo-League')
    expect(s.hasLogo).toBe(false)
    expect(s.logoUrl).toBeNull()
    expect(s.loaded).toBe(true)
  })

  it('uploadLogo sends the file and stores the new version', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse({ hasLogo: true, logoVersion: 'v2' }))
    vi.stubGlobal('fetch', f)
    const s = useBrandingStore()
    const blob = new Blob([new Uint8Array([1])], { type: 'image/png' })
    expect(await s.uploadLogo(blob)).toBe(true)
    expect(f.mock.calls[0]?.[0]).toBe('/api/admin/branding/logo')
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'PUT', body: blob })
    expect(s.hasLogo).toBe(true)
    expect(s.logoVersion).toBe('v2')
  })

  it('uploadLogo failure surfaces the problem detail and keeps state', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(problem(422, 'Imagen inválida')))
    const s = useBrandingStore()
    expect(await s.uploadLogo(new Blob(['x']))).toBe(false)
    expect(s.error).toBe('Imagen inválida')
    expect(s.hasLogo).toBe(false)
  })

  it('removeLogo clears logo state on 204', async () => {
    const f = vi.fn()
      .mockResolvedValueOnce(jsonResponse({ siteName: 'A', hasLogo: true, logoVersion: 'v1' }))
      .mockResolvedValueOnce(new Response(null, { status: 204 }))
    vi.stubGlobal('fetch', f)
    const s = useBrandingStore()
    await s.load()
    expect(await s.removeLogo()).toBe(true)
    expect(f.mock.calls[1]?.[1]).toMatchObject({ method: 'DELETE' })
    expect(s.hasLogo).toBe(false)
    expect(s.logoVersion).toBeNull()
    expect(s.siteName).toBe('A')
  })

  it('saveSiteName stores the response', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse({ siteName: 'Nueva', hasLogo: false, logoVersion: null }))
    vi.stubGlobal('fetch', f)
    const s = useBrandingStore()
    expect(await s.saveSiteName('Nueva')).toBe(true)
    expect(f.mock.calls[0]?.[0]).toBe('/api/admin/branding')
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'PUT', body: '{"siteName":"Nueva"}' })
    expect(s.siteName).toBe('Nueva')
  })

  it('saveSiteName failure sets the error', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(problem(422, 'Nombre inválido')))
    const s = useBrandingStore()
    expect(await s.saveSiteName('x')).toBe(false)
    expect(s.error).toBe('Nombre inválido')
    expect(s.siteName).toBe('evo-League')
  })
})
