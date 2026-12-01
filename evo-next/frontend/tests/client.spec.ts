import { afterEach, describe, expect, it, vi } from 'vitest'
import { ApiError, apiDelete, apiGet, apiPost, apiPut, setUnauthorizedHandler } from '@/api/client'

function mockFetch(status: number, body: unknown, contentType = 'application/json') {
  const fn = vi.fn().mockResolvedValue(
    new Response(body === null ? null : JSON.stringify(body), {
      status,
      headers: body === null ? {} : { 'Content-Type': contentType },
    }),
  )
  vi.stubGlobal('fetch', fn)
  return fn
}

afterEach(() => {
  vi.unstubAllGlobals()
  setUnauthorizedHandler(() => {})
})

describe('api client', () => {
  it('unwraps the success envelope and sends same-origin credentials', async () => {
    const fetchMock = mockFetch(200, { ok: true, data: { a: 1 } })
    await expect(apiGet<{ a: number }>('/api/x')).resolves.toEqual({ a: 1 })
    const init = fetchMock.mock.calls[0]?.[1] as RequestInit
    expect(init.credentials).toBe('same-origin')
    expect(init.method).toBe('GET')
  })

  it('sends JSON bodies for post and put, none for delete', async () => {
    const fetchMock = mockFetch(200, { ok: true, data: null })
    await apiPost('/api/x', { n: 1 })
    await apiPut('/api/x', { n: 2 })
    await apiDelete('/api/x')
    const [post, put, del] = fetchMock.mock.calls.map((c) => c[1] as RequestInit)
    expect(post?.body).toBe('{"n":1}')
    expect((post?.headers as Record<string, string>)['Content-Type']).toBe('application/json')
    expect(put?.method).toBe('PUT')
    expect(del?.method).toBe('DELETE')
    expect(del?.body).toBeUndefined()
  })

  it('maps problem+json to ApiError', async () => {
    mockFetch(
      422,
      { type: 'about:blank', title: 'Invalid', status: 422, detail: 'bad serial' },
      'application/problem+json',
    )
    const err = await apiPost('/api/x', {}).catch((e: unknown) => e)
    expect(err).toBeInstanceOf(ApiError)
    expect(err).toMatchObject({ status: 422, title: 'Invalid', detail: 'bad serial' })
  })

  it('builds a fallback ApiError for non-JSON failures', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response('boom', { status: 502 })))
    await expect(apiGet('/api/x')).rejects.toMatchObject({ status: 502 })
  })

  it('invokes the 401 hook and still rejects', async () => {
    mockFetch(401, { type: 'about:blank', title: 'Unauthorized', status: 401, detail: 'no' }, 'application/problem+json')
    const hook = vi.fn()
    setUnauthorizedHandler(hook)
    await expect(apiGet('/api/x')).rejects.toBeInstanceOf(ApiError)
    expect(hook).toHaveBeenCalledOnce()
  })
})
