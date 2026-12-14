import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useTournamentsStore } from '@/stores/tournaments'
import { detailFixture, jsonResponse, standing } from './fixtures'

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

  it('reset posts to /reset, replaces detail with the draft and updates the list row', async () => {
    const draft = detailFixture()
    draft.tournament.status = 'draft'
    draft.matches = []
    const f = vi.fn().mockResolvedValue(jsonResponse(draft))
    vi.stubGlobal('fetch', f)
    const s = useTournamentsStore()
    s.list = [{ ...detailFixture().tournament }]
    expect(await s.reset(7)).toBe(true)
    expect(f.mock.calls[0]?.[0]).toBe('/api/admin/tournaments/7/reset')
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'POST' })
    expect(s.detail?.tournament.status).toBe('draft')
    expect(s.list[0]?.status).toBe('draft')
  })

  it('reset reports failure and keeps the error message', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse({ type: 'x', title: 'C', status: 409, detail: 'ya es borrador' }, 409)))
    const s = useTournamentsStore()
    expect(await s.reset(7)).toBe(false)
    expect(s.error).toBe('ya es borrador')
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

  it('advance and draw refresh detail', async () => {
    const f = vi
      .fn()
      .mockResolvedValueOnce(jsonResponse(detailFixture()))
      .mockResolvedValueOnce(jsonResponse({}))
      .mockResolvedValueOnce(jsonResponse(detailFixture()))
    vi.stubGlobal('fetch', f)
    const s = useTournamentsStore()
    await s.advance(7)
    expect(f.mock.calls[0]?.[0]).toBe('/api/admin/tournaments/7/advance')
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'POST' })
    await s.draw(7, 'seeded')
    expect(f.mock.calls[1]?.[0]).toBe('/api/admin/tournaments/7/draw')
    expect(f.mock.calls[2]?.[0]).toBe('/api/tournaments/7')
    expect(s.detail).not.toBeNull()
  })

  it('advance replaces detail with the new phase and its ties', async () => {
    const next = detailFixture({ finalStandings: [standing(1, 1)], podium: { first: 1, second: 2, third: null } })
    next.tournament.status = 'final_league'
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse(next)))
    const s = useTournamentsStore()
    await s.advance(7)
    expect(s.detail?.tournament.status).toBe('final_league')
    expect(s.detail?.finalStandings).toHaveLength(1)
    expect(s.detail?.podium?.first).toBe(1)
  })

  it('create forwards the format fields', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse(summary))
    vi.stubGlobal('fetch', f)
    const s = useTournamentsStore()
    await s.create({ name: 'Liga', numGroups: 1, qualifiersPerGroup: 1, groupLegs: 2, finalFormat: 'none' })
    expect(JSON.parse(f.mock.calls[0]?.[1].body)).toMatchObject({ finalFormat: 'none', groupLegs: 2 })
  })

  it('failures set the problem detail and return false', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse({ type: 'x', title: 'Conflict', status: 409, detail: 'Faltan partidos' }, 409)))
    const s = useTournamentsStore()
    expect(await s.advance(7)).toBe(false)
    expect(s.error).toBe('Faltan partidos')
    expect(s.loading).toBe(false)
  })

  it('create forwards the knockout-only payload and draw refreshes an empty-standings detail', async () => {
    const d = detailFixture({ standings: {} })
    d.tournament.groupStage = false
    const f = vi.fn().mockResolvedValueOnce(jsonResponse({ ...summary, groupStage: false })).mockResolvedValueOnce(jsonResponse({})).mockResolvedValueOnce(jsonResponse(d))
    vi.stubGlobal('fetch', f)
    const s = useTournamentsStore()
    await s.create({ name: 'Copa', groupStage: false, finalFormat: 'knockout', knockoutLegs: 1, finalLegs: 2, thirdPlace: true })
    expect(JSON.parse(f.mock.calls[0]?.[1].body)).toEqual({ name: 'Copa', groupStage: false, finalFormat: 'knockout', knockoutLegs: 1, finalLegs: 2, thirdPlace: true })
    expect(s.list[0]?.groupStage).toBe(false)
    expect(await s.draw(7, 'random')).toBe(true)
    expect(s.detail?.standings).toEqual({})
  })

  it('a draw 422 sets the error and keeps detail untouched', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse({ type: 'x', title: 'Unprocessable', status: 422, detail: 'Se necesitan al menos 2 inscripciones' }, 422)))
    const s = useTournamentsStore()
    expect(await s.draw(7, 'random')).toBe(false)
    expect(s.error).toBe('Se necesitan al menos 2 inscripciones')
    expect(s.detail).toBeNull()
  })
})
