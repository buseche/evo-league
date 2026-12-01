import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { usePlayerStore } from '@/stores/player'
import { jsonResponse, match } from './fixtures'

beforeEach(() => {
  setActivePinia(createPinia())
  vi.unstubAllGlobals()
})

describe('player store', () => {
  it('loadFirst replaces matches and stores the cursor', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse({ items: [match(5), match(4)], nextCursor: 4 }))
    vi.stubGlobal('fetch', f)
    const s = usePlayerStore()
    await s.loadFirst(2)
    expect(f.mock.calls[0]?.[0]).toBe('/api/me/matches?limit=2')
    expect(s.matches.map((m) => m.id)).toEqual([5, 4])
    expect(s.nextCursor).toBe(4)
    expect(s.hasMore).toBe(true)
    expect(s.loading).toBe(false)
  })

  it('loadMore appends, dedupes by id and updates the cursor', async () => {
    const f = vi
      .fn()
      .mockResolvedValueOnce(jsonResponse({ items: [match(5), match(4)], nextCursor: 4 }))
      .mockResolvedValueOnce(jsonResponse({ items: [match(4), match(3)], nextCursor: null }))
    vi.stubGlobal('fetch', f)
    const s = usePlayerStore()
    await s.loadFirst(2)
    await s.loadMore()
    expect(f.mock.calls[1]?.[0]).toBe('/api/me/matches?cursor=4&limit=2')
    expect(s.matches.map((m) => m.id)).toEqual([5, 4, 3])
    expect(s.nextCursor).toBeNull()
    expect(s.hasMore).toBe(false)
  })

  it('loadMore does nothing when nextCursor is null', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse({ items: [match(1)], nextCursor: null }))
    vi.stubGlobal('fetch', f)
    const s = usePlayerStore()
    await s.loadFirst()
    await s.loadMore()
    expect(f).toHaveBeenCalledTimes(1)
  })

  it('loadFirst failure sets error and keeps list empty', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(jsonResponse({ type: 'x', title: 'Boom', status: 500, detail: 'fallo' }, 500)),
    )
    const s = usePlayerStore()
    await s.loadFirst()
    expect(s.error).toBe('fallo')
    expect(s.matches).toEqual([])
    expect(s.loading).toBe(false)
  })

  it('a retry after an error clears it', async () => {
    const f = vi
      .fn()
      .mockResolvedValueOnce(jsonResponse({ type: 'x', title: 'Boom', status: 500 }, 500))
      .mockResolvedValueOnce(jsonResponse({ items: [match(1)], nextCursor: null }))
    vi.stubGlobal('fetch', f)
    const s = usePlayerStore()
    await s.loadFirst()
    await s.loadFirst()
    expect(s.error).toBeNull()
    expect(s.matches).toHaveLength(1)
  })

  it('loadMore failure keeps existing matches and sets error', async () => {
    const f = vi
      .fn()
      .mockResolvedValueOnce(jsonResponse({ items: [match(2)], nextCursor: 2 }))
      .mockResolvedValueOnce(jsonResponse({ type: 'x', title: 'Boom', status: 500, detail: 'caido' }, 500))
    vi.stubGlobal('fetch', f)
    const s = usePlayerStore()
    await s.loadFirst()
    await s.loadMore()
    expect(s.matches).toHaveLength(1)
    expect(s.error).toBe('caido')
    expect(s.nextCursor).toBe(2)
  })

  it('loadProfiles and loadSummary store data', async () => {
    const profiles = [{ id: 1, name: 'ike', rating: 1500, points: 10, rank: 3, disconnects: 0, secondsPlayed: 60 }]
    const summary = { played: 4, won: 2, drawn: 1, lost: 1, goalsFor: 7, goalsAgainst: 3 }
    vi.stubGlobal(
      'fetch',
      vi.fn().mockImplementation((url: string) =>
        Promise.resolve(jsonResponse(url.includes('profiles') ? profiles : summary)),
      ),
    )
    const s = usePlayerStore()
    await s.loadProfiles()
    await s.loadSummary()
    expect(s.profiles).toEqual(profiles)
    expect(s.summary).toEqual(summary)
  })
})
