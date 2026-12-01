import type { Envelope, Problem } from './types'

export class ApiError extends Error {
  readonly status: number
  readonly title: string
  readonly detail: string
  readonly type: string

  constructor(problem: Problem) {
    super(problem.detail ?? problem.title)
    this.name = 'ApiError'
    this.status = problem.status
    this.title = problem.title
    this.detail = problem.detail ?? problem.title
    this.type = problem.type
  }
}

type UnauthorizedHandler = () => void

let onUnauthorized: UnauthorizedHandler = () => {}

// The auth store registers here so the client stays free of store imports.
export function setUnauthorizedHandler(handler: UnauthorizedHandler): void {
  onUnauthorized = handler
}

function isProblem(value: unknown): value is Problem {
  return typeof value === 'object' && value !== null && 'status' in value && 'title' in value
}

async function readJson(res: Response): Promise<unknown> {
  try {
    return await res.json()
  } catch {
    return undefined
  }
}

async function toError(res: Response): Promise<ApiError> {
  const body = await readJson(res)
  if (isProblem(body)) return new ApiError(body)
  return new ApiError({ type: 'about:blank', title: res.statusText || 'Request failed', status: res.status })
}

async function send<T>(path: string, init: RequestInit): Promise<T> {
  let res: Response
  try {
    res = await fetch(path, init)
  } catch {
    throw new ApiError({ type: 'about:blank', title: 'Network error', status: 0, detail: 'No se pudo contactar con el servidor' })
  }
  if (!res.ok) {
    if (res.status === 401) onUnauthorized()
    throw await toError(res)
  }
  const json = (await readJson(res)) as Envelope<T> | undefined
  return json?.data as T
}

async function request<T>(method: string, path: string, body?: unknown, extraHeaders: Record<string, string> = {}): Promise<T> {
  const headers: Record<string, string> = { Accept: 'application/json', ...extraHeaders }
  const init: RequestInit = { method, credentials: 'same-origin', headers }
  if (body !== undefined) {
    headers['Content-Type'] = 'application/json'
    init.body = JSON.stringify(body)
  }
  return send<T>(path, init)
}

// Uploads send the file bytes untouched; metadata travels in the query string.
function rawRequest<T>(method: string, path: string, body: ArrayBuffer | Blob, query: Record<string, string | undefined>): Promise<T> {
  const params = new URLSearchParams()
  for (const [k, v] of Object.entries(query)) if (v !== undefined && v !== '') params.set(k, v)
  const qs = params.toString()
  const headers = { Accept: 'application/json', 'Content-Type': 'application/octet-stream' }
  return send<T>(qs ? `${path}?${qs}` : path, { method, credentials: 'same-origin', headers, body })
}

export const apiPostRaw = <T>(path: string, body: ArrayBuffer | Blob, query: Record<string, string | undefined> = {}) =>
  rawRequest<T>('POST', path, body, query)
export const apiPutRaw = <T>(path: string, body: ArrayBuffer | Blob, query: Record<string, string | undefined> = {}) =>
  rawRequest<T>('PUT', path, body, query)

export const apiGet = <T>(path: string, headers?: Record<string, string>) => request<T>('GET', path, undefined, headers)
export const apiPost = <T>(path: string, body?: unknown) => request<T>('POST', path, body)
export const apiPut = <T>(path: string, body?: unknown) => request<T>('PUT', path, body)
export const apiDelete = <T>(path: string) => request<T>('DELETE', path)
