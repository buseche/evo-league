import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useGuideStore } from '@/stores/guide'
import { jsonResponse } from './fixtures'

let f: ReturnType<typeof vi.fn>
beforeEach(() => {
  vi.unstubAllGlobals()
  f = vi.fn()
  vi.stubGlobal('fetch', f)
  setActivePinia(createPinia())
})

describe('guide store', () => {
  it('loads the guide', async () => {
    f.mockResolvedValueOnce(jsonResponse({ title: 'Guía', body: '# Hola', updatedAt: '2026-01-01T00:00:00Z' }))
    const s = useGuideStore()
    expect(await s.load()).toBe(true)
    expect(f.mock.calls[0]?.[0]).toBe('/api/guide')
    expect(s.title).toBe('Guía')
    expect(s.body).toBe('# Hola')
    expect(s.loaded).toBe(true)
  })

  it('keeps an error message when loading fails', async () => {
    f.mockResolvedValueOnce(jsonResponse({ type: 'about:blank', title: 'x', status: 500, detail: 'Caído' }, 500))
    const s = useGuideStore()
    expect(await s.load()).toBe(false)
    expect(s.error).toBe('Caído')
    expect(s.loaded).toBe(true)
  })

  it('saves title and body and applies the response', async () => {
    f.mockResolvedValueOnce(jsonResponse({ title: 'T', body: 'B', updatedAt: 'now' }))
    const s = useGuideStore()
    expect(await s.save('T', 'B')).toBe(true)
    expect(f.mock.calls[0]?.[0]).toBe('/api/admin/guide')
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'PUT', body: '{"title":"T","body":"B"}' })
    expect(s.updatedAt).toBe('now')
  })

  it('reports save errors without touching the stored guide', async () => {
    f.mockResolvedValueOnce(jsonResponse({ type: 'about:blank', title: 'x', status: 422, detail: 'Título inválido' }, 422))
    const s = useGuideStore()
    s.title = 'Old'
    expect(await s.save('', 'B')).toBe(false)
    expect(s.error).toBe('Título inválido')
    expect(s.title).toBe('Old')
  })

  it('uploads an image as raw bytes and returns its url', async () => {
    f.mockResolvedValueOnce(jsonResponse({ id: 3, url: '/api/guide/images/3' }))
    const s = useGuideStore()
    const blob = new Blob([new Uint8Array(4)], { type: 'image/png' })
    expect(await s.uploadImage(blob)).toEqual({ url: '/api/guide/images/3' })
    expect(f.mock.calls[0]?.[0]).toBe('/api/admin/guide/images')
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'POST', body: blob })
  })

  it('returns the server error when the upload fails', async () => {
    f.mockResolvedValueOnce(jsonResponse({ type: 'about:blank', title: 'x', status: 422, detail: 'Imagen inválida' }, 422))
    expect(await useGuideStore().uploadImage(new Blob([new Uint8Array(1)]))).toEqual({ error: 'Imagen inválida' })
  })
})
