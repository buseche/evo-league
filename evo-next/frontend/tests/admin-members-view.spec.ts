import { beforeEach, describe, expect, it, vi } from 'vitest'
import { notify, resetNotify } from './notifyMock'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import AdminMembersView from '@/views/AdminMembersView.vue'
import { useAuthStore } from '@/stores/auth'
import { jsonResponse } from './fixtures'
import { bodyOf, callsTo, member, mockRoutes, problem, sessionUser, type Handler } from './adminFixtures'

vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())

const counts = { pending: 2, active: 5, banned: 1, rejected: 3 }
const LIST = 'GET /api/admin/members?status=pending&limit=25'

async function mountView(permissions: string[], extra: Record<string, Handler> = {}, pending = [member(1, { mail: 'a@b.c' }), member(2)]) {
  const f = mockRoutes({
    [LIST]: () => jsonResponse({ items: pending, nextCursor: null }),
    'GET /api/admin/members/counts': () => jsonResponse(counts),
    ...extra,
  })
  const pinia = createPinia()
  setActivePinia(pinia)
  useAuthStore().user = sessionUser(permissions)
  const w = mount(AdminMembersView, { attachTo: document.body, global: { plugins: [pinia] } })
  await flushPromises()
  return { w, f }
}

beforeEach(() => {
  vi.unstubAllGlobals()
  resetNotify()
  document.body.innerHTML = ''
})

describe('AdminMembersView', () => {
  it('renders tabs with counts, rows, email only when present and es-ES join date', async () => {
    const { w } = await mountView(['players.approve'])
    expect(w.findAll('[role="tab"]').map((t) => t.text().replace(/\s+/g, ' '))).toEqual(['Pendientes 2', 'Activos 5', 'Baneados 1', 'Rechazados 3', 'Todos 11'])
    const rows = w.findAll('[data-test="member-row"]')
    expect(rows).toHaveLength(2)
    expect(rows[0]!.find('[data-test="mail"]').text()).toBe('a@b.c')
    expect(rows[1]!.find('[data-test="mail"]').text()).toBe('')
    expect(rows[0]!.text()).toContain('mar 2026')
    expect(rows[0]!.find('[data-test="status"]').text()).toBe('Pendiente')
  })

  it('shows actions by permission', async () => {
    const approver = await mountView(['players.approve'])
    expect(approver.w.find('[data-test="approve"]').exists()).toBe(true)
    expect(approver.w.find('[data-test="history-toggle"]').exists()).toBe(false)

    const active = member(3, { status: 'active' })
    const banner = await mountView(['players.ban'], { 'GET /api/admin/members?status=active&limit=25': () => jsonResponse({ items: [active], nextCursor: null }) })
    expect(banner.w.find('[data-test="approve"]').exists()).toBe(false)
    await banner.w.find('[data-test="tab-active"]').trigger('click')
    await flushPromises()
    for (const k of ['ban', 'warn', 'history-toggle']) expect(banner.w.find(`[data-test="${k}"]`).exists()).toBe(true)
    expect(banner.w.find('[data-test="reject"]').exists()).toBe(false)
  })

  it('a ban-only user starts on the active tab', async () => {
    const { f } = await mountView(['players.ban'], { 'GET /api/admin/members?status=active&limit=25': () => jsonResponse({ items: [], nextCursor: null }) })
    expect(callsTo(f, 'GET /api/admin/members?status=active&limit=25')).toHaveLength(1)
  })

  it('approves a row, drops it and refreshes the counts from the response', async () => {
    const { w, f } = await mountView(['players.approve'], { 'POST /api/admin/members/1/approve': () => jsonResponse(member(1, { status: 'active' })) })
    await w.find('[data-test="approve"]').trigger('click')
    await flushPromises()
    expect(callsTo(f, 'POST /api/admin/members/1/approve')).toHaveLength(1)
    expect(w.findAll('[data-test="member-row"]')).toHaveLength(1)
    expect(w.find('[data-test="tab-pending"]').text()).toContain('1')
    expect(w.find('[data-test="tab-active"]').text()).toContain('6')
    expect(notify.success).toHaveBeenCalledWith('Jugador aprobado')
  })

  it('shows an inline error when approve fails', async () => {
    const { w } = await mountView(['players.approve'], { 'POST /api/admin/members/1/approve': () => jsonResponse(problem(409, 'Ya aprobado'), 409) })
    await w.find('[data-test="approve"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-test="action-error"]').text()).toBe('Ya aprobado')
    expect(w.findAll('[data-test="member-row"]')).toHaveLength(2)
  })

  it('reject modal focuses the first field, validates 1-50 chars, fills from the quick select and submits', async () => {
    const { w, f } = await mountView(['players.approve'], { 'POST /api/admin/members/1/reject': () => jsonResponse(member(1, { status: 'rejected' })) })
    await w.find('[data-test="reject"]').trigger('click')
    await flushPromises()
    expect(document.activeElement).toBe(w.find('[data-test="quick-reason"]').element)
    await w.find('[data-test="action-form"]').trigger('submit')
    expect(w.find('[data-test="validation"]').text()).toContain('obligatorio')
    await w.find('[data-test="reason"]').setValue('x'.repeat(51))
    await w.find('[data-test="action-form"]').trigger('submit')
    expect(w.find('[data-test="validation"]').text()).toContain('50')
    expect(callsTo(f, 'POST /api/admin/members/1/reject')).toHaveLength(0)
    await w.find('[data-test="quick-reason"]').setValue('Serial duplicado')
    expect((w.find('[data-test="reason"]').element as HTMLInputElement).value).toBe('Serial duplicado')
    await w.find('[data-test="action-form"]').trigger('submit')
    await flushPromises()
    expect(bodyOf(callsTo(f, 'POST /api/admin/members/1/reject')[0])).toEqual({ reason: 'Serial duplicado' })
    expect(w.find('[data-test="modal"]').exists()).toBe(false)
    expect(w.findAll('[data-test="member-row"]')).toHaveLength(1)
    expect(notify.success).toHaveBeenCalledWith('Solicitud rechazada')
  })

  it('closes the modal with Escape and Cancel', async () => {
    const { w } = await mountView(['players.approve'])
    await w.find('[data-test="reject"]').trigger('click')
    await w.find('[data-test="modal"]').trigger('keydown', { key: 'Escape' })
    expect(w.find('[data-test="modal"]').exists()).toBe(false)
    await w.find('[data-test="reject"]').trigger('click')
    await w.find('[data-test="cancel"]').trigger('click')
    expect(w.find('[data-test="modal"]').exists()).toBe(false)
  })

  describe('ban and warn modals', () => {
    const active = member(3, { status: 'active' })
    const open = async (extra: Record<string, Handler>) => {
      const ctx = await mountView(['players.ban'], { 'GET /api/admin/members?status=active&limit=25': () => jsonResponse({ items: [active], nextCursor: null }), ...extra })
      await ctx.w.find('[data-test="tab-active"]').trigger('click')
      await flushPromises()
      return ctx
    }

    it('bans permanently by default, trimming the reason and omitting empty link', async () => {
      const { w, f } = await open({ 'POST /api/admin/members/3/ban': () => jsonResponse(member(3, { status: 'banned' })) })
      await w.find('[data-test="ban"]').trigger('click')
      expect(document.activeElement).toBe(w.find('[data-test="reason"]').element)
      await w.find('[data-test="reason"]').setValue('  insultos  ')
      await w.find('[data-test="action-form"]').trigger('submit')
      await flushPromises()
      expect(bodyOf(callsTo(f, 'POST /api/admin/members/3/ban')[0])).toEqual({ reason: 'insultos' })
      expect(w.findAll('[data-test="member-row"]')).toHaveLength(0)
      expect(notify.success).toHaveBeenCalledWith('Jugador baneado')
    })

    it('sends preset days and forum link', async () => {
      const { w, f } = await open({ 'POST /api/admin/members/3/ban': () => jsonResponse(member(3, { status: 'banned' })) })
      await w.find('[data-test="ban"]').trigger('click')
      await w.find('[data-test="reason"]').setValue('spam')
      await w.find('[data-test="duration"]').setValue('15')
      await w.find('[data-test="forum-link"]').setValue('https://foro/x')
      await w.find('[data-test="action-form"]').trigger('submit')
      await flushPromises()
      expect(bodyOf(callsTo(f, 'POST /api/admin/members/3/ban')[0])).toEqual({ reason: 'spam', days: 15, forumLink: 'https://foro/x' })
    })

    it('validates reason length 100 and custom days', async () => {
      const { w, f } = await open({})
      await w.find('[data-test="ban"]').trigger('click')
      await w.find('[data-test="reason"]').setValue('x'.repeat(101))
      await w.find('[data-test="duration"]').setValue('custom')
      await w.find('[data-test="custom-days"]').setValue('0')
      await w.find('[data-test="action-form"]').trigger('submit')
      const text = w.find('[data-test="validation"]').text()
      expect(text).toContain('100')
      expect(text).toContain('días')
      expect(callsTo(f, 'POST /api/admin/members/3/ban')).toHaveLength(0)
    })

    it('shows the server error inline and keeps the modal open', async () => {
      const { w } = await open({ 'POST /api/admin/members/3/ban': () => jsonResponse(problem(409, 'Ya baneado'), 409) })
      await w.find('[data-test="ban"]').trigger('click')
      await w.find('[data-test="reason"]').setValue('x')
      await w.find('[data-test="action-form"]').trigger('submit')
      await flushPromises()
      expect(w.find('[data-test="modal-error"]').text()).toBe('Ya baneado')
      expect(w.find('[data-test="modal"]').exists()).toBe(true)
      expect(notify.success).not.toHaveBeenCalled()
    })

    it('warn keeps the row unchanged and closes the modal', async () => {
      const { w, f } = await open({ 'POST /api/admin/members/3/warn': () => new Response(null, { status: 204 }) })
      await w.find('[data-test="warn"]').trigger('click')
      await w.find('[data-test="reason"]').setValue('cuidado')
      await w.find('[data-test="duration"]').setValue('7')
      await w.find('[data-test="action-form"]').trigger('submit')
      await flushPromises()
      expect(bodyOf(callsTo(f, 'POST /api/admin/members/3/warn')[0])).toEqual({ reason: 'cuidado', days: 7 })
      expect(w.find('[data-test="modal"]').exists()).toBe(false)
      expect(w.findAll('[data-test="member-row"]')).toHaveLength(1)
      expect(notify.success).toHaveBeenCalledWith('Advertencia enviada')
    })
  })

  it('unbans only after confirm and shows ban reason with expiry', async () => {
    const banned = member(4, { status: 'banned', activeBan: { id: 1, reason: 'spam', expiresAt: '2026-04-01T00:00:00Z', forumLink: null } })
    const { w, f } = await mountView(['players.ban'], {
      'GET /api/admin/members?status=banned&limit=25': () => jsonResponse({ items: [banned], nextCursor: null }),
      'POST /api/admin/members/4/unban': () => jsonResponse(member(4, { status: 'active' })),
    })
    await w.find('[data-test="tab-banned"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-test="ban-info"]').text()).toContain('spam')
    expect(w.find('[data-test="ban-info"]').text()).toContain('hasta')
    notify.confirm.mockResolvedValueOnce(false)
    await w.find('[data-test="unban"]').trigger('click')
    await flushPromises()
    expect(callsTo(f, 'POST /api/admin/members/4/unban')).toHaveLength(0)
    expect(notify.success).not.toHaveBeenCalled()
    await w.find('[data-test="unban"]').trigger('click')
    await flushPromises()
    expect(notify.confirm).toHaveBeenLastCalledWith(expect.objectContaining({ text: expect.stringContaining('Player4') }))
    expect(notify.success).toHaveBeenCalledWith('Jugador desbaneado')
    expect(callsTo(f, 'POST /api/admin/members/4/unban')).toHaveLength(1)
    expect(w.findAll('[data-test="member-row"]')).toHaveLength(0)
  })

  it('expands the history of a member', async () => {
    const active = member(3, { status: 'active' })
    const { w } = await mountView(['players.ban'], {
      'GET /api/admin/members?status=active&limit=25': () => jsonResponse({ items: [active], nextCursor: null }),
      'GET /api/admin/members/3/history': () => jsonResponse([{ id: 1, type: 'B', active: true, reason: 'spam', forumLink: null, createdAt: '2026-03-01T00:00:00Z', expiresAt: null }]),
    })
    await w.find('[data-test="tab-active"]').trigger('click')
    await flushPromises()
    await w.find('[data-test="history-toggle"]').trigger('click')
    await flushPromises()
    expect(w.findAll('[data-test="history-row"]')).toHaveLength(1)
    expect(w.find('[data-test="history"]').text()).toContain('Baneo')
    await w.find('[data-test="history-toggle"]').trigger('click')
    expect(w.find('[data-test="history"]').exists()).toBe(false)
  })

  it('debounces the search and paginates with Cargar mas', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    const { w, f } = await mountView(['players.approve'], {
      'GET /api/admin/members?status=pending&q=ik&limit=25': () => jsonResponse({ items: [member(7)], nextCursor: 7 }),
      'GET /api/admin/members?status=pending&q=ik&cursor=7&limit=25': () => jsonResponse({ items: [member(8)], nextCursor: null }),
    })
    const input = w.find('[data-test="search"]')
    await input.setValue('i')
    await input.setValue('ik')
    await vi.advanceTimersByTimeAsync(299)
    expect(callsTo(f, 'GET /api/admin/members?status=pending&q=ik&limit=25')).toHaveLength(0)
    await vi.advanceTimersByTimeAsync(2)
    await flushPromises()
    expect(w.findAll('[data-test="member-row"]')).toHaveLength(1)
    await w.find('[data-test="load-more"]').trigger('click')
    await flushPromises()
    expect(w.findAll('[data-test="member-row"]')).toHaveLength(2)
    expect(w.find('[data-test="load-more"]').exists()).toBe(false)
    vi.useRealTimers()
  })
})
