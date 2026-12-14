import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useEmblemsStore } from '@/stores/emblems'
import { jsonResponse } from './fixtures'

const items = (n: number) => Array.from({ length: n }, (_, i) => ({ teamIndex: i, sourcePageUrl: `https://football-logos.cc/x/t${i}/` }))
const summary = (n: number) => ({ stored: n, failed: 0, results: Array.from({ length: n }, (_, i) => ({ teamIndex: i, stored: true, reason: null })) })

beforeEach(() => {
  setActivePinia(createPinia())
  vi.unstubAllGlobals()
})

describe('emblems store', () => {
  it('stops at the first failed chunk, marks its items and keeps the earlier results', async () => {
    const f = vi.fn()
      .mockResolvedValueOnce(jsonResponse(summary(25)))
      .mockResolvedValueOnce(jsonResponse({ type: 'x', title: 'Bad Gateway', status: 502, detail: 'fuente no disponible' }, 502))
      .mockResolvedValue(jsonResponse([]))
    vi.stubGlobal('fetch', f)
    const s = useEmblemsStore()
    await s.importItems(1, items(60))
    expect(f.mock.calls.filter((c) => c[1]?.method === 'PUT')).toHaveLength(2)
    expect(s.results.filter((r) => r.stored)).toHaveLength(25)
    expect(s.results.filter((r) => r.reason === 'network')).toHaveLength(25)
    expect(s.error).toBe('fuente no disponible')
    expect(s.importing).toBe(false)
  })

  it('remove reports failure without refreshing', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse({ type: 'x', title: 'Not Found', status: 404, detail: 'emblem not found' }, 404))
    vi.stubGlobal('fetch', f)
    const s = useEmblemsStore()
    expect(await s.remove(1, 4)).toBe(false)
    expect(s.error).toBe('emblem not found')
    expect(f).toHaveBeenCalledTimes(1)
  })
})
