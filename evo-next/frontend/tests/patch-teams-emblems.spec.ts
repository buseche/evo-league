import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import PatchTeamsPanel from '@/components/PatchTeamsPanel.vue'
import { jsonResponse } from './fixtures'
import { notify, resetNotify } from './notifyMock'

vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())

const team = (index: number, over: Record<string, unknown> = {}) => ({ index, name: `Team ${index}`, abbr: `T${index}`, kind: 'club', renamed: false, hasEmblem: false, emblemVersion: null, ...over })

async function open(rows: unknown[], extra: (() => Response)[] = []) {
  const f = vi.fn().mockImplementationOnce(async () => jsonResponse(rows))
  for (const r of extra) f.mockImplementationOnce(async () => r())
  vi.stubGlobal('fetch', f)
  const pinia = createPinia()
  setActivePinia(pinia)
  const w = mount(PatchTeamsPanel, { props: { patchId: 5 }, global: { plugins: [pinia] } })
  await flushPromises()
  return { w, f }
}

beforeEach(() => {
  vi.unstubAllGlobals()
  resetNotify()
})

describe('PatchTeamsPanel emblems', () => {
  it('shows each team emblem (or a fallback) next to its name', async () => {
    const { w } = await open([team(0, { hasEmblem: true, emblemVersion: 'abc' }), team(1)])
    const rows = w.findAll('[data-test="team-row"]')
    expect(rows[0]?.find('img').attributes('src')).toBe('/api/patches/5/teams/0/emblem?v=abc')
    expect(rows[1]?.find('[data-test="emblem-fallback"]').exists()).toBe(true)
  })

  it('shows the football-logos.cc credit only when some team has an emblem', async () => {
    const none = await open([team(0)])
    expect(none.w.find('[data-test="emblem-credit"]').exists()).toBe(false)
    const some = await open([team(0, { hasEmblem: true, emblemVersion: 'abc' })])
    expect(some.w.find('[data-test="emblem-credit"]').text()).toContain('Emblemas: football-logos.cc')
  })

  it('opens the import dialog and closes it', async () => {
    const { w } = await open([team(0)], [() => jsonResponse([])])
    await w.find('[data-test="import-emblems"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-test="emblem-modal"]').exists()).toBe(true)
    await w.find('[data-test="close"]').trigger('click')
    expect(w.find('[data-test="emblem-modal"]').exists()).toBe(false)
  })

  it('removes an emblem after confirmation and refreshes the row', async () => {
    const { w, f } = await open(
      [team(0, { hasEmblem: true, emblemVersion: 'abc' })],
      [() => new Response(null, { status: 204 }), () => jsonResponse([team(0)])],
    )
    await w.find('[data-test="remove-emblem"]').trigger('click')
    await flushPromises()
    expect(notify.confirm).toHaveBeenCalled()
    expect(f.mock.calls[1]?.[0]).toBe('/api/admin/patches/5/emblems/0')
    expect(f.mock.calls[1]?.[1]).toMatchObject({ method: 'DELETE' })
    expect(w.find('[data-test="remove-emblem"]').exists()).toBe(false)
    expect(w.find('img').exists()).toBe(false)
  })

  it('does not remove when the admin cancels', async () => {
    notify.confirm.mockResolvedValue(false)
    const { w, f } = await open([team(0, { hasEmblem: true, emblemVersion: 'abc' })])
    await w.find('[data-test="remove-emblem"]').trigger('click')
    await flushPromises()
    expect(f).toHaveBeenCalledTimes(1)
  })
})
