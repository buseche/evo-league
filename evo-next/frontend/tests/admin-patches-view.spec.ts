import { beforeEach, describe, expect, it, vi } from 'vitest'
import { notify, resetNotify } from './notifyMock'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import AdminPatchesView from '@/views/AdminPatchesView.vue'
import { detectFormat, defaultName, isValidHash } from '@/utils/patchImport'
import { jsonResponse } from './fixtures'

vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())

const previewData = {
  format: 'of', teamCount: 3, playerCount: 60,
  teams: [{ index: 0, name: 'Brasil', abbr: 'BRA', kind: 'national', renamed: false }, { index: 1, name: 'Boca', abbr: 'BOC', kind: 'club', renamed: false }],
  warnings: ['Equipo duplicado', 'Nombre truncado'],
}
const listed = [{ id: 1, name: 'Evo 2026', sixPatchHash: 'a'.repeat(32), importedAt: '2026-03-05T14:30:00Z', teamCount: 100, playerCount: 2000 }]

async function mountView(extra: (() => Promise<Response>)[] = []) {
  const f = vi.fn().mockResolvedValueOnce(jsonResponse(listed))
  for (const r of extra) f.mockImplementationOnce(r)
  vi.stubGlobal('fetch', f)
  const pinia = createPinia()
  setActivePinia(pinia)
  const w = mount(AdminPatchesView, { global: { plugins: [pinia] } })
  await flushPromises()
  return { w, f }
}

async function pick(w: ReturnType<typeof mount>, fileName: string, size = 10) {
  const file = new File([new Uint8Array(size)], fileName)
  const input = w.find('[data-test="file"]')
  Object.defineProperty(input.element, 'files', { value: [file], configurable: true })
  await input.trigger('change')
  return file
}

beforeEach(() => {
  vi.unstubAllGlobals()
  resetNotify()
})

describe('patch import helpers', () => {
  it('detects the format from the file name', () => {
    expect(detectFormat('KONAMI-WE6FE-OPT')).toBe('of')
    expect(detectFormat('teams.CSV')).toBe('csv')
    expect(detectFormat('data.json')).toBe('json')
    expect(detectFormat('weird.dat')).toBe('of')
    expect(defaultName('teams.csv')).toBe('teams')
    expect(defaultName('KONAMI-OPT')).toBe('KONAMI-OPT')
  })

  it('validates 32 hex chars, empty allowed', () => {
    expect(isValidHash('')).toBe(true)
    expect(isValidHash('a'.repeat(32))).toBe(true)
    expect(isValidHash('g'.repeat(32))).toBe(false)
    expect(isValidHash('a'.repeat(31))).toBe(false)
  })
})

describe('AdminPatchesView', () => {
  it('lists imported patches and deletes after confirmation', async () => {
    const { w, f } = await mountView([() => Promise.resolve(new Response(null, { status: 204 }))])
    expect(w.findAll('[data-test="patch-row"]')).toHaveLength(1)
    expect(w.text()).toContain('Evo 2026')
    notify.confirm.mockResolvedValueOnce(false)
    await w.find('[data-test="delete"]').trigger('click')
    await flushPromises()
    expect(f).toHaveBeenCalledTimes(1)
    expect(notify.success).not.toHaveBeenCalled()
    await w.find('[data-test="delete"]').trigger('click')
    await flushPromises()
    expect(notify.confirm).toHaveBeenLastCalledWith(expect.objectContaining({ danger: true }))
    expect(notify.success).toHaveBeenCalledWith('Parche eliminado')
    expect(f.mock.calls[1]?.[1]).toMatchObject({ method: 'DELETE' })
    expect(w.findAll('[data-test="patch-row"]')).toHaveLength(0)
  })

  it('auto-detects format and default name; import is disabled before preview', async () => {
    const { w } = await mountView()
    await pick(w, 'teams.csv')
    expect((w.find('[data-test="format"]').element as HTMLSelectElement).value).toBe('csv')
    expect((w.find('[data-test="name"]').element as HTMLInputElement).value).toBe('teams')
    expect(w.find('[data-test="import"]').attributes('disabled')).toBeDefined()
    await pick(w, 'KONAMI-WE6FE-OPT')
    expect((w.find('[data-test="format"]').element as HTMLSelectElement).value).toBe('of')
  })

  it('rejects files over 5 MB', async () => {
    const { w } = await mountView()
    await pick(w, 'big.csv', 5 * 1024 * 1024 + 1)
    expect(w.find('[data-test="err-file"]').exists()).toBe(true)
    expect(w.find('[data-test="preview"]').attributes('disabled')).toBeDefined()
  })

  it('previews counts, warnings and teams, then enables and performs the import', async () => {
    const { w, f } = await mountView([
      () => Promise.resolve(jsonResponse(previewData)),
      () => Promise.resolve(jsonResponse({ ...listed[0], id: 2, name: 'teams' }, 201)),
    ])
    await pick(w, 'teams.csv')
    await w.find('[data-test="preview"]').trigger('click')
    await flushPromises()
    expect(f.mock.calls[1]?.[0]).toBe('/api/admin/patches/preview?format=csv')
    expect(w.find('[data-test="preview-teams"]').text()).toBe('3')
    expect(w.find('[data-test="preview-players"]').text()).toBe('60')
    expect(w.findAll('[data-test="warning"]')).toHaveLength(2)
    expect(w.findAll('[data-test="preview-team"]')).toHaveLength(2)
    expect(w.find('[data-test="import"]').attributes('disabled')).toBeUndefined()
    await w.find('[data-test="hash"]').setValue('b'.repeat(32))
    await w.find('[data-test="import"]').trigger('click')
    await flushPromises()
    expect(f.mock.calls[2]?.[0]).toBe(`/api/admin/patches?format=csv&name=teams&sixPatchHash=${'b'.repeat(32)}`)
    expect(w.findAll('[data-test="patch-row"]')).toHaveLength(2)
    expect(w.find('[data-test="preview-panel"]').exists()).toBe(false)
    expect(notify.success).toHaveBeenCalledWith('Parche importado')
  })

  it('blocks import on an invalid hash and when the format changes after preview', async () => {
    const { w } = await mountView([() => Promise.resolve(jsonResponse(previewData))])
    await pick(w, 'teams.csv')
    await w.find('[data-test="preview"]').trigger('click')
    await flushPromises()
    await w.find('[data-test="hash"]').setValue('zz')
    expect(w.find('[data-test="err-hash"]').exists()).toBe(true)
    expect(w.find('[data-test="import"]').attributes('disabled')).toBeDefined()
    await w.find('[data-test="hash"]').setValue('')
    expect(w.find('[data-test="import"]').attributes('disabled')).toBeUndefined()
    await w.find('[data-test="format"]').setValue('json')
    expect(w.find('[data-test="preview-panel"]').exists()).toBe(false)
    expect(w.find('[data-test="import"]').attributes('disabled')).toBeDefined()
  })

  it('shows the problem detail when the preview fails', async () => {
    const { w } = await mountView([() => Promise.resolve(jsonResponse({ type: 'x', title: 'Bad', status: 422, detail: 'Formato inválido' }, 422))])
    await pick(w, 'teams.csv')
    await w.find('[data-test="preview"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-test="error"]').text()).toBe('Formato inválido')
    expect(w.find('[data-test="import"]').attributes('disabled')).toBeDefined()
  })

  it('shows the national-names warning as a prominent alert in the preview', async () => {
    const warning = 'Los nombres de selecciones no vienen en el option file'
    const { w } = await mountView([() => Promise.resolve(jsonResponse({ ...previewData, warnings: [warning] }))])
    await pick(w, 'KONAMI-WE6FE-OPT')
    await w.find('[data-test="preview"]').trigger('click')
    await flushPromises()
    const alert = w.find('[data-test="preview-panel"] .alert.alert-warning[data-test="warning"]')
    expect(alert.text()).toContain(warning)
  })
})

describe('AdminPatchesView teams panel', () => {
  const rows = [
    { index: 0, name: 'Boca', abbr: 'BOC', kind: 'club', renamed: false },
    { index: 1, name: 'Brazil', abbr: 'BRA', kind: 'national', renamed: false },
    { index: 2, name: 'Chile', abbr: 'CHI', kind: 'national', renamed: true },
  ]
  const open = async (extra: (() => Promise<Response>)[] = []) => {
    const m = await mountView([() => Promise.resolve(jsonResponse(rows)), ...extra])
    await m.w.find('[data-test="teams-toggle"]').trigger('click')
    await flushPromises()
    return m
  }

  it('expands to list teams with kind and edited badges, and the national help text', async () => {
    const { w, f } = await open()
    expect(f.mock.calls[1]?.[0]).toBe('/api/admin/patches/1/teams')
    expect(w.findAll('[data-test="team-row"]')).toHaveLength(3)
    expect(w.findAll('[data-test="badge-renamed"]')).toHaveLength(1)
    expect(w.text()).toContain('Los nombres de selecciones no vienen en el option file; revisa y renombra las que el parche reutiliza.')
    await w.find('[data-test="teams-toggle"]').trigger('click')
    expect(w.find('[data-test="teams-panel"]').exists()).toBe(false)
  })

  it('filters by kind and by text', async () => {
    const { w } = await open()
    await w.find('[data-test="kind-filter"]').setValue('club')
    expect(w.findAll('[data-test="team-row"]')).toHaveLength(1)
    await w.find('[data-test="kind-filter"]').setValue('national')
    await w.find('[data-test="text-filter"]').setValue('chi')
    expect(w.findAll('[data-test="team-row"]')).toHaveLength(1)
    expect(w.find('[data-test="team-row"]').text()).toContain('Chile')
  })

  it('edits a row, saves and shows the edited badge', async () => {
    const saved = { index: 1, name: 'Bolivia', abbr: 'BOL', kind: 'national', renamed: true }
    const { w, f } = await open([() => Promise.resolve(jsonResponse(saved))])
    await w.findAll('[data-test="edit"]')[1]!.trigger('click')
    await w.find('[data-test="edit-name"]').setValue('  Bolivia ')
    await w.find('[data-test="edit-abbr"]').setValue('BOL')
    await w.find('[data-test="save"]').trigger('click')
    await flushPromises()
    expect(f.mock.calls[2]?.[0]).toBe('/api/admin/patches/1/teams/1')
    expect(f.mock.calls[2]?.[1]).toMatchObject({ method: 'PUT', body: JSON.stringify({ name: 'Bolivia', abbr: 'BOL' }) })
    expect(w.find('[data-test="edit-name"]').exists()).toBe(false)
    expect(w.findAll('[data-test="badge-renamed"]')).toHaveLength(2)
    expect(w.text()).toContain('Bolivia')
    expect(notify.success).toHaveBeenCalledWith('Equipo renombrado')
  })

  it('blocks saving an empty name or an abbreviation over 16 chars, and cancel restores the row', async () => {
    const { w, f } = await open()
    await w.findAll('[data-test="edit"]')[0]!.trigger('click')
    await w.find('[data-test="edit-name"]').setValue('   ')
    await w.find('[data-test="save"]').trigger('click')
    expect(w.find('[data-test="err-edit"]').exists()).toBe(true)
    await w.find('[data-test="edit-name"]').setValue('Ok')
    await w.find('[data-test="edit-abbr"]').setValue('x'.repeat(17))
    await w.find('[data-test="save"]').trigger('click')
    expect(w.find('[data-test="err-edit"]').exists()).toBe(true)
    expect(f).toHaveBeenCalledTimes(2)
    await w.find('[data-test="cancel"]').trigger('click')
    expect(w.find('[data-test="edit-name"]').exists()).toBe(false)
    expect(w.text()).toContain('Boca')
  })

  it('shows the server problem detail inline when saving fails', async () => {
    const { w } = await open([() => Promise.resolve(jsonResponse({ type: 'x', title: 'Bad', status: 422, detail: 'Nombre demasiado largo' }, 422))])
    await w.findAll('[data-test="edit"]')[0]!.trigger('click')
    await w.find('[data-test="edit-name"]').setValue('Nuevo')
    await w.find('[data-test="save"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-test="err-edit"]').text()).toBe('Nombre demasiado largo')
    expect(w.find('[data-test="edit-name"]').exists()).toBe(true)
  })
})
