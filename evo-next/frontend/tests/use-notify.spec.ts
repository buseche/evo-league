import { beforeEach, describe, expect, it, vi } from 'vitest'

const h = vi.hoisted(() => {
  const toastFire = vi.fn().mockResolvedValue({})
  const fire = vi.fn()
  const mixin = vi.fn(() => ({ fire: toastFire }))
  return { toastFire, fire, mixin, stopTimer: vi.fn(), resumeTimer: vi.fn() }
})

vi.mock('sweetalert2', () => ({
  default: { fire: h.fire, mixin: h.mixin, stopTimer: h.stopTimer, resumeTimer: h.resumeTimer },
}))

import { useNotify } from '@/composables/useNotify'

const lastDialog = () => h.fire.mock.calls.at(-1)![0] as Record<string, unknown>
const lastToast = () => h.toastFire.mock.calls.at(-1)![0] as Record<string, unknown>

beforeEach(() => {
  h.fire.mockReset().mockResolvedValue({ isConfirmed: true })
  h.toastFire.mockClear()
  h.mixin.mockClear()
})

describe('useNotify.confirm', () => {
  it('maps isConfirmed to a boolean and defaults the Spanish labels', async () => {
    expect(await useNotify().confirm({ title: 'Seguro?' })).toBe(true)
    expect(lastDialog()).toMatchObject({
      title: 'Seguro?', showCancelButton: true, confirmButtonText: 'Confirmar', cancelButtonText: 'Cancelar', reverseButtons: true,
    })
  })

  it.each([
    ['cancel', { isConfirmed: false, isDenied: false, isDismissed: true, dismiss: 'cancel' }],
    ['escape', { isConfirmed: false, isDismissed: true, dismiss: 'esc' }],
    ['backdrop', { isConfirmed: false, isDismissed: true, dismiss: 'backdrop' }],
    ['empty', {}],
  ])('resolves false on %s', async (_n, result) => {
    h.fire.mockResolvedValue(result)
    expect(await useNotify().confirm({ title: 'x' })).toBe(false)
  })

  it('danger uses a red confirm button, warning icon and focuses cancel', async () => {
    await useNotify().confirm({ title: 'Borrar', text: 'Detalle', confirmText: 'Eliminar', cancelText: 'No', danger: true })
    const o = lastDialog()
    expect(o).toMatchObject({
      text: 'Detalle', confirmButtonText: 'Eliminar', cancelButtonText: 'No', icon: 'warning', focusCancel: true, reverseButtons: true,
    })
    expect(o.confirmButtonColor).toMatch(/^#/)
  })

  it('non-danger does not focus cancel nor force a color', async () => {
    await useNotify().confirm({ title: 'x' })
    const o = lastDialog()
    expect(o.focusCancel).toBeFalsy()
    expect(o.confirmButtonColor).toBeUndefined()
  })

  it('keeps built-in focus and Escape handling enabled', async () => {
    await useNotify().confirm({ title: 'x', danger: true })
    const o = lastDialog()
    expect(o.allowEscapeKey).not.toBe(false)
    expect(o.allowOutsideClick).not.toBe(false)
    expect(o.returnFocus).not.toBe(false)
  })

  it('never passes html and sends hostile names only as text/title', async () => {
    const evil = '<img src=x onerror=alert(1)>'
    await useNotify().confirm({ title: evil, text: `Eliminar "${evil}"?`, danger: true })
    const o = lastDialog()
    expect(Object.keys(o)).not.toContain('html')
    expect(Object.keys(o)).not.toContain('footer')
    expect(o.title).toBe(evil)
    expect(o.text).toBe(`Eliminar "${evil}"?`)
  })
})

describe('useNotify toasts', () => {
  it('builds the toast mixin with the agreed config', async () => {
    await useNotify().success('Guardado')
    expect(h.mixin).toHaveBeenCalledWith(expect.objectContaining({
      toast: true, position: 'top-end', timer: 3000, timerProgressBar: true, showConfirmButton: false,
      customClass: { container: 'evo-toast' },
    }))
    const cfg = (h.mixin.mock.calls as unknown as Array<[Record<string, unknown>]>)[0]![0]
    expect(Object.keys(cfg)).not.toContain('html')
    expect(cfg.backdrop).toBeUndefined()
  })

  it.each(['success', 'error', 'info'] as const)('%s fires a toast with that icon and the message as title', async (kind) => {
    await useNotify()[kind]('Hola')
    expect(lastToast()).toEqual({ icon: kind, title: 'Hola' })
  })

  it('passes hostile messages as title only', async () => {
    await useNotify().success('<img src=x onerror=alert(1)>')
    expect(Object.keys(lastToast())).not.toContain('html')
    expect(lastToast().title).toBe('<img src=x onerror=alert(1)>')
  })

  it('pauses the timer on hover and resumes on leave', async () => {
    await useNotify().info('x')
    const { didOpen } = (h.mixin.mock.calls as unknown as Array<[{ didOpen: (t: HTMLElement) => void }]>)[0]![0]
    const el = document.createElement('div')
    didOpen(el)
    el.dispatchEvent(new Event('mouseenter'))
    expect(h.stopTimer).toHaveBeenCalled()
    el.dispatchEvent(new Event('mouseleave'))
    expect(h.resumeTimer).toHaveBeenCalled()
  })
})
