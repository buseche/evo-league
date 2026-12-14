import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { usePatchesStore } from '@/stores/patches'
import { jsonResponse } from './fixtures'
import type { PatchPreview, PatchSummary, PatchTeam } from '@/api/types'

export const patch = (id: number, over: Partial<PatchSummary> = {}): PatchSummary => ({
  id, name: `Patch ${id}`, sixPatchHash: null, importedAt: '2026-03-05T14:30:00Z', teamCount: 100, playerCount: 2000, ...over,
})
const previewData: PatchPreview = {
  format: 'csv', teamCount: 2, playerCount: 40,
  teams: [{ index: 0, name: 'Brasil', abbr: 'BRA', kind: 'national', renamed: false, hasEmblem: false, emblemVersion: null }],
  warnings: ['dup'],
}
const bytes = new Uint8Array([1]).buffer

beforeEach(() => {
  setActivePinia(createPinia())
  vi.unstubAllGlobals()
})

describe('patches store', () => {
  it('load populates the list', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse([patch(1), patch(2)]))
    vi.stubGlobal('fetch', f)
    const s = usePatchesStore()
    await s.load()
    expect(s.list.map((p) => p.id)).toEqual([1, 2])
    expect(f.mock.calls[0]?.[0]).toBe('/api/admin/patches')
  })

  it('runPreview posts raw bytes with the format and stores the preview', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse(previewData))
    vi.stubGlobal('fetch', f)
    const s = usePatchesStore()
    expect(await s.runPreview(bytes, 'csv')).toBe(true)
    expect(f.mock.calls[0]?.[0]).toBe('/api/admin/patches/preview?format=csv')
    expect(f.mock.calls[0]?.[1].body).toBe(bytes)
    expect(s.preview?.warnings).toEqual(['dup'])
  })

  it('importFile sends name and hash, and replaces a same-name entry', async () => {
    const f = vi.fn().mockResolvedValueOnce(jsonResponse([patch(1, { name: 'A' }), patch(2)])).mockResolvedValueOnce(jsonResponse(patch(3, { name: 'A' })))
    vi.stubGlobal('fetch', f)
    const s = usePatchesStore()
    await s.load()
    expect(await s.importFile(bytes, { format: 'of', name: 'A', sixPatchHash: 'a'.repeat(32) })).toBe(true)
    expect(f.mock.calls[1]?.[0]).toBe(`/api/admin/patches?format=of&name=A&sixPatchHash=${'a'.repeat(32)}`)
    expect(s.list.map((p) => p.id)).toEqual([3, 2])
  })

  it('remove drops the patch from the list', async () => {
    const f = vi.fn().mockResolvedValueOnce(jsonResponse([patch(1), patch(2)])).mockResolvedValueOnce(new Response(null, { status: 204 }))
    vi.stubGlobal('fetch', f)
    const s = usePatchesStore()
    await s.load()
    expect(await s.remove(1)).toBe(true)
    expect(s.list.map((p) => p.id)).toEqual([2])
    expect(f.mock.calls[1]?.[1]).toMatchObject({ method: 'DELETE' })
  })

  it('failures expose the problem detail and return false', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse({ type: 'x', title: 'Conflict', status: 409, detail: 'Un torneo usa este parche' }, 409)))
    const s = usePatchesStore()
    expect(await s.remove(1)).toBe(false)
    expect(s.error).toBe('Un torneo usa este parche')
    expect(s.loading).toBe(false)
  })

  describe('teams', () => {
    const team = (index: number, over: Partial<PatchTeam> = {}): PatchTeam => ({ index, name: `T${index}`, abbr: `A${index}`, kind: 'club', renamed: false, hasEmblem: false, emblemVersion: null, ...over })

    it('loadTeams fetches once per patch and caches the rows', async () => {
      const f = vi.fn().mockResolvedValue(jsonResponse([team(0), team(1)]))
      vi.stubGlobal('fetch', f)
      const s = usePatchesStore()
      expect(await s.loadTeams(7)).toBe(true)
      expect(f.mock.calls[0]?.[0]).toBe('/api/admin/patches/7/teams')
      expect(s.teamsByPatch[7]?.map((t) => t.index)).toEqual([0, 1])
      await s.loadTeams(7)
      expect(f).toHaveBeenCalledTimes(1)
    })

    it('renameTeam PUTs the payload and updates the cached row as renamed', async () => {
      const f = vi.fn().mockResolvedValueOnce(jsonResponse([team(0), team(1)])).mockResolvedValueOnce(jsonResponse(team(1, { name: 'Bolivia', abbr: 'BOL', renamed: true })))
      vi.stubGlobal('fetch', f)
      const s = usePatchesStore()
      await s.loadTeams(7)
      expect(await s.renameTeam(7, 1, { name: 'Bolivia', abbr: 'BOL' })).toBe(true)
      expect(f.mock.calls[1]?.[0]).toBe('/api/admin/patches/7/teams/1')
      expect(f.mock.calls[1]?.[1]).toMatchObject({ method: 'PUT', body: JSON.stringify({ name: 'Bolivia', abbr: 'BOL' }) })
      expect(s.teamsByPatch[7]?.[1]).toMatchObject({ name: 'Bolivia', renamed: true })
      expect(s.teamsByPatch[7]?.[0]?.renamed).toBe(false)
    })

    it('renameTeam failure sets teamError, keeps the row and clears pending', async () => {
      const f = vi.fn().mockResolvedValueOnce(jsonResponse([team(0)])).mockResolvedValueOnce(jsonResponse({ type: 'x', title: 'Bad', status: 422, detail: 'Nombre inválido' }, 422))
      vi.stubGlobal('fetch', f)
      const s = usePatchesStore()
      await s.loadTeams(7)
      expect(await s.renameTeam(7, 0, { name: 'x' })).toBe(false)
      expect(s.teamError).toBe('Nombre inválido')
      expect(s.teamsByPatch[7]?.[0]?.name).toBe('T0')
      expect(s.savingTeam).toBe(false)
    })
  })
})
