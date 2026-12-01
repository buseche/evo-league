import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useMembersStore } from '@/stores/members'
import { jsonResponse } from './fixtures'
import { bodyOf, callsTo, member, mockRoutes, problem } from './adminFixtures'

const counts = { pending: 2, active: 5, banned: 1, rejected: 0 }

beforeEach(() => {
  vi.unstubAllGlobals()
  setActivePinia(createPinia())
})

describe('members store', () => {
  it('loads a tab with status, search and cursor in the query string', async () => {
    const f = mockRoutes({
      'GET /api/admin/members?status=active&q=ike&limit=25': () => jsonResponse({ items: [member(1, { status: 'active' })], nextCursor: 1 }),
      'GET /api/admin/members?status=active&q=ike&cursor=1&limit=25': () => jsonResponse({ items: [member(2, { status: 'active' })], nextCursor: null }),
    })
    const s = useMembersStore()
    s.filter = 'active'
    s.query = 'ike'
    await s.load()
    expect(s.items.map((m) => m.id)).toEqual([1])
    expect(s.nextCursor).toBe(1)
    await s.loadMore()
    expect(s.items.map((m) => m.id)).toEqual([1, 2])
    expect(s.nextCursor).toBeNull()
    await s.loadMore()
    expect(f.mock.calls).toHaveLength(2)
  })

  it('ignores a stale list response after the filter changed', async () => {
    let release: (r: Response) => void = () => {}
    const f = vi.fn((url: string) =>
      url.includes('status=pending')
        ? new Promise<Response>((r) => (release = r))
        : Promise.resolve(jsonResponse({ items: [member(9, { status: 'active' })], nextCursor: null })),
    )
    vi.stubGlobal('fetch', f)
    const s = useMembersStore()
    const first = s.load()
    await s.setFilter('active')
    release(jsonResponse({ items: [member(1)], nextCursor: null }))
    await first
    expect(s.items.map((m) => m.id)).toEqual([9])
  })

  it('stores the list error', async () => {
    mockRoutes({ 'GET /api/admin/members?status=pending&limit=25': () => jsonResponse(problem(403, 'Sin permiso'), 403) })
    const s = useMembersStore()
    await s.load()
    expect(s.error).toBe('Sin permiso')
  })

  it('loadCounts keeps the previous value when the request fails', async () => {
    mockRoutes({ 'GET /api/admin/members/counts': () => jsonResponse(counts) })
    const s = useMembersStore()
    await s.loadCounts()
    expect(s.counts).toEqual(counts)
    mockRoutes({})
    await s.loadCounts()
    expect(s.counts).toEqual(counts)
  })

  it('approve moves the count between statuses and drops the row from the pending tab', async () => {
    mockRoutes({
      'GET /api/admin/members?status=pending&limit=25': () => jsonResponse({ items: [member(1), member(2)], nextCursor: null }),
      'GET /api/admin/members/counts': () => jsonResponse(counts),
      'POST /api/admin/members/1/approve': () => jsonResponse(member(1, { status: 'active' })),
    })
    const s = useMembersStore()
    await s.load()
    await s.loadCounts()
    expect(await s.approve(s.items[0]!)).toBeNull()
    expect(s.items.map((m) => m.id)).toEqual([2])
    expect(s.counts).toEqual({ pending: 1, active: 6, banned: 1, rejected: 0 })
  })

  it('on the all tab the row is replaced in place', async () => {
    mockRoutes({
      'GET /api/admin/members?status=all&limit=25': () => jsonResponse({ items: [member(1, { status: 'active' })], nextCursor: null }),
      'POST /api/admin/members/1/ban': () => jsonResponse(member(1, { status: 'banned', activeBan: { id: 4, reason: 'x', expiresAt: null, forumLink: null } })),
    })
    const s = useMembersStore()
    s.filter = 'all'
    await s.load()
    expect(await s.ban(s.items[0]!, { reason: 'x' })).toBeNull()
    expect(s.items[0]!.status).toBe('banned')
    expect(s.items).toHaveLength(1)
  })

  it('sends reject, ban, warn and unban payloads and returns the server error', async () => {
    const f = mockRoutes({
      'POST /api/admin/members/1/reject': () => jsonResponse(problem(422, 'Motivo invalido'), 422),
      'POST /api/admin/members/1/ban': () => jsonResponse(member(1, { status: 'banned' })),
      'POST /api/admin/members/1/warn': () => new Response(null, { status: 204 }),
      'POST /api/admin/members/1/unban': () => jsonResponse(member(1, { status: 'active' })),
    })
    const s = useMembersStore()
    const m = member(1)
    expect(await s.reject(m, 'x')).toBe('Motivo invalido')
    expect(await s.ban(m, { reason: 'r', days: 7, forumLink: 'https://f' })).toBeNull()
    expect(bodyOf(callsTo(f, 'POST /api/admin/members/1/ban')[0])).toEqual({ reason: 'r', days: 7, forumLink: 'https://f' })
    expect(await s.warn(m, { reason: 'w' })).toBeNull()
    expect(await s.unban(m)).toBeNull()
  })
})
