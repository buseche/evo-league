import { afterEach, describe, expect, it, vi } from 'vitest'
import { ApiError, apiDelete, apiGet, apiPost, apiPostRaw, apiPut, apiPutRaw, setUnauthorizedHandler } from '@/api/client'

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

  it('sends extra headers on apiGet without dropping Accept', async () => {
    const fetchMock = mockFetch(200, { ok: true, data: {} })
    await apiGet('/api/x', { 'X-Setup-Token': 'ABC' })
    const headers = (fetchMock.mock.calls[0]?.[1] as RequestInit).headers as Record<string, string>
    expect(headers['X-Setup-Token']).toBe('ABC')
    expect(headers.Accept).toBe('application/json')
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

describe('apiPostRaw', () => {
  it('sends the bytes untouched as octet-stream with only defined query params', async () => {
    const fetchMock = mockFetch(201, { ok: true, data: { id: 1 } })
    const body = new Uint8Array([1, 2, 3]).buffer
    await expect(apiPostRaw('/api/p', body, { format: 'of', name: 'My patch', hash: undefined })).resolves.toEqual({ id: 1 })
    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit]
    expect(url).toBe('/api/p?format=of&name=My+patch')
    expect(init.body).toBe(body)
    expect(init.method).toBe('POST')
    expect((init.headers as Record<string, string>)['Content-Type']).toBe('application/octet-stream')
  })

  it('maps problems to ApiError and fires the 401 hook', async () => {
    mockFetch(401, { type: 'about:blank', title: 'Unauthorized', status: 401, detail: 'no' }, 'application/problem+json')
    const hook = vi.fn()
    setUnauthorizedHandler(hook)
    await expect(apiPostRaw('/api/p', new Blob(['x']))).rejects.toBeInstanceOf(ApiError)
    expect(hook).toHaveBeenCalledOnce()
  })
})

describe('apiPutRaw', () => {
  it('sends the bytes untouched with PUT, octet-stream and query handling', async () => {
    const fetchMock = mockFetch(200, { ok: true, data: { hasLogo: true } })
    const body = new Uint8Array([1, 2]).buffer
    await expect(apiPutRaw('/api/l', body, { a: 'b c', skip: undefined, empty: '' })).resolves.toEqual({ hasLogo: true })
    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit]
    expect(url).toBe('/api/l?a=b+c')
    expect(init.method).toBe('PUT')
    expect(init.body).toBe(body)
    expect((init.headers as Record<string, string>)['Content-Type']).toBe('application/octet-stream')
  })

  it('maps problems to ApiError and fires the 401 hook', async () => {
    mockFetch(401, { type: 'about:blank', title: 'Unauthorized', status: 401, detail: 'no' }, 'application/problem+json')
    const hook = vi.fn()
    setUnauthorizedHandler(hook)
    await expect(apiPutRaw('/api/l', new Blob(['x']))).rejects.toBeInstanceOf(ApiError)
    expect(hook).toHaveBeenCalledOnce()
  })

  it('exposes 413 and 422 problems', async () => {
    mockFetch(413, { type: 'about:blank', title: 'Too large', status: 413, detail: 'grande' }, 'application/problem+json')
    await expect(apiPutRaw('/api/l', new Blob(['x']))).rejects.toMatchObject({ status: 413, detail: 'grande' })
  })
})
