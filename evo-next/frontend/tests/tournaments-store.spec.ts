import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useTournamentsStore } from '@/stores/tournaments'
import { detailFixture, jsonResponse } from './fixtures'

const summary = detailFixture().tournament

beforeEach(() => {
  setActivePinia(createPinia())
  vi.unstubAllGlobals()
})

describe('tournaments store', () => {
  it('loadList and loadDetail populate state', async () => {
    const f = vi.fn().mockImplementation((url: string) =>
      Promise.resolve(jsonResponse(url === '/api/tournaments' ? [summary] : detailFixture())),
    )
    vi.stubGlobal('fetch', f)
    const s = useTournamentsStore()
    await s.loadList()
    await s.loadDetail(7)
    expect(s.list).toHaveLength(1)
    expect(s.detail?.tournament.id).toBe(7)
    expect(f.mock.calls[1]?.[0]).toBe('/api/tournaments/7')
  })

  it('loadMine stores my tournaments', async () => {
    const mine = [{ id: 7, name: 'Copa', status: 'groups', groupLabel: 'A', myEntryId: 1 }]
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse(mine)))
    const s = useTournamentsStore()
    await s.loadMine()
    expect(s.myTournaments).toEqual(mine)
  })

  it('create prepends and remove drops from the list', async () => {
    const f = vi.fn().mockResolvedValueOnce(jsonResponse(summary)).mockResolvedValueOnce(jsonResponse(null))
    vi.stubGlobal('fetch', f)
    const s = useTournamentsStore()
    expect(await s.create({ name: 'Copa Evo', numGroups: 1, qualifiersPerGroup: 2, groupLegs: 1 })).toBe(true)
    expect(s.list.map((t) => t.id)).toEqual([7])
    await s.remove(7)
    expect(s.list).toEqual([])
    expect(f.mock.calls[1]?.[1]).toMatchObject({ method: 'DELETE' })
  })

  it('saveScore replaces detail from the response', async () => {
    const updated = detailFixture({ champion: 1 })
    const f = vi.fn().mockResolvedValue(jsonResponse(updated))
    vi.stubGlobal('fetch', f)
    const s = useTournamentsStore()
    await s.saveScore(7, 3, { homeScore: 1, awayScore: 1, penaltiesWinner: 'home' })
    expect(s.detail?.champion).toBe(1)
    expect(f.mock.calls[0]?.[0]).toBe('/api/admin/tournaments/7/matches/3')
    expect(JSON.parse(f.mock.calls[0]?.[1].body)).toEqual({ homeScore: 1, awayScore: 1, penaltiesWinner: 'home' })
  })

  it('startKnockout and draw refresh detail', async () => {
    const f = vi
      .fn()
      .mockResolvedValueOnce(jsonResponse(detailFixture()))
      .mockResolvedValueOnce(jsonResponse({}))
      .mockResolvedValueOnce(jsonResponse(detailFixture()))
    vi.stubGlobal('fetch', f)
    const s = useTournamentsStore()
    await s.startKnockout(7)
    expect(f.mock.calls[0]?.[0]).toBe('/api/admin/tournaments/7/knockout')
    await s.draw(7, 'seeded')
    expect(f.mock.calls[1]?.[0]).toBe('/api/admin/tournaments/7/draw')
    expect(f.mock.calls[2]?.[0]).toBe('/api/tournaments/7')
    expect(s.detail).not.toBeNull()
  })

  it('failures set the problem detail and return false', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse({ type: 'x', title: 'Conflict', status: 409, detail: 'Faltan partidos' }, 409)))
    const s = useTournamentsStore()
    expect(await s.startKnockout(7)).toBe(false)
    expect(s.error).toBe('Faltan partidos')
    expect(s.loading).toBe(false)
  })
})
