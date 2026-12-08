import { beforeEach, describe, expect, it, vi } from 'vitest'
import { notify, resetNotify } from './notifyMock'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import SerialPanel from '@/components/SerialPanel.vue'
import { useProfileStore } from '@/stores/profile'
import { jsonResponse } from './fixtures'
import { ownerProfile } from './profileFixtures'

vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())

const problem = (status: number, detail: string) => jsonResponse({ type: 'about:blank', title: 'x', status, detail }, status)

function mountPanel(serial: string | null) {
  const pinia = createPinia()
  setActivePinia(pinia)
  useProfileStore().me = ownerProfile({ serial })
  return mount(SerialPanel, { global: { plugins: [pinia] } })
}

beforeEach(() => {
  vi.unstubAllGlobals()
  resetNotify()
})

describe('SerialPanel', () => {
  it('shows the current serial or that none is registered', () => {
    expect(mountPanel(null).get('[data-test="serial-status"]').text()).toContain('No registrado')
    const w = mountPanel('ABCD-EFGH-IJKL-MNOP-QRST')
    expect(w.get('[data-test="serial-status"]').text()).toContain('Registrado: ABCD-EFGH-IJKL-MNOP-QRST')
    expect((w.get('[data-test="serial-input"]').element as HTMLInputElement).value).toBe('')
  })

  it('requires both fields before calling the API', async () => {
    const f = vi.fn()
    vi.stubGlobal('fetch', f)
    const w = mountPanel(null)
    await w.get('[data-test="serial-form"]').trigger('submit')
    expect(f).not.toHaveBeenCalled()
    expect(w.get('[data-test="serial-error"]').text()).not.toBe('')
  })

  it('submits, updates the status, clears the inputs and notifies', async () => {
    const f = vi.fn().mockResolvedValue(jsonResponse(ownerProfile({ serial: 'AAAA-BBBB-CCCC-DDDD-EEEE' })))
    vi.stubGlobal('fetch', f)
    const w = mountPanel(null)
    await w.get('[data-test="serial-input"]').setValue('AAAA-BBBB-CCCC-DDDD-EEEE')
    await w.get('[data-test="serial-password"]').setValue('pw')
    await w.get('[data-test="serial-form"]').trigger('submit')
    await flushPromises()
    expect(f.mock.calls[0]?.[0]).toBe('/api/me/serial')
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'PUT', body: JSON.stringify({ serial: 'AAAA-BBBB-CCCC-DDDD-EEEE', password: 'pw' }) })
    expect(w.get('[data-test="serial-status"]').text()).toContain('Registrado: AAAA-BBBB-CCCC-DDDD-EEEE')
    expect((w.get('[data-test="serial-input"]').element as HTMLInputElement).value).toBe('')
    expect((w.get('[data-test="serial-password"]').element as HTMLInputElement).value).toBe('')
    expect(notify.success).toHaveBeenCalled()
  })

  it('shows the server error and keeps the typed serial on failure', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(problem(403, 'current password is incorrect')))
    const w = mountPanel(null)
    await w.get('[data-test="serial-input"]').setValue('AAAA-BBBB-CCCC-DDDD-EEEE')
    await w.get('[data-test="serial-password"]').setValue('bad')
    await w.get('[data-test="serial-form"]').trigger('submit')
    await flushPromises()
    expect(w.get('[data-test="serial-error"]').text()).toContain('current password is incorrect')
    expect((w.get('[data-test="serial-input"]').element as HTMLInputElement).value).toBe('AAAA-BBBB-CCCC-DDDD-EEEE')
    expect((w.get('[data-test="serial-password"]').element as HTMLInputElement).value).toBe('')
  })
})
