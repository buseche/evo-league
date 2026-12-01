import { beforeEach, describe, expect, it, vi } from 'vitest'
import { notify, resetNotify } from './notifyMock'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import AdminBrandingView from '@/views/AdminBrandingView.vue'
import { useBrandingStore } from '@/stores/branding'
import { validateLogo, validateSiteName } from '@/utils/branding'
import { jsonResponse } from './fixtures'

vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())

function mountView(initial: { siteName?: string; hasLogo?: boolean; logoVersion?: string | null } = {}) {
  const f = vi.fn()
  vi.stubGlobal('fetch', f)
  const pinia = createPinia()
  setActivePinia(pinia)
  const store = useBrandingStore()
  Object.assign(store, initial)
  const w = mount(AdminBrandingView, { global: { plugins: [pinia] } })
  return { w, f, store }
}

async function pick(w: ReturnType<typeof mount>, type: string, size = 10, name = 'logo.png') {
  const file = new File([new Uint8Array(size)], name, { type })
  const input = w.find('[data-test="file"]')
  Object.defineProperty(input.element, 'files', { value: [file], configurable: true })
  await input.trigger('change')
  return file
}

beforeEach(() => {
  vi.unstubAllGlobals()
  resetNotify()
})

describe('branding validators', () => {
  it('accepts allowed types within 1 MB, rejects the rest', () => {
    expect(validateLogo({ type: 'image/png', size: 1024 * 1024 })).toBeNull()
    expect(validateLogo({ type: 'image/webp', size: 5 })).toBeNull()
    expect(validateLogo({ type: 'image/svg+xml', size: 5 })).toContain('SVG')
    expect(validateLogo({ type: 'application/pdf', size: 5 })).toContain('Formato')
    expect(validateLogo({ type: 'image/png', size: 1024 * 1024 + 1 })).toContain('1 MB')
  })

  it('validates the site name length 1-40 after trimming', () => {
    expect(validateSiteName('  ')).not.toBeNull()
    expect(validateSiteName('a')).toBeNull()
    expect(validateSiteName('a'.repeat(40))).toBeNull()
    expect(validateSiteName('a'.repeat(41))).not.toBeNull()
  })
})

describe('AdminBrandingView', () => {
  it('declares the accepted image types on the input', () => {
    const { w } = mountView()
    expect(w.find('[data-test="file"]').attributes('accept')).toBe('image/png,image/jpeg,image/gif,image/webp')
  })

  it('blocks invalid type and oversize files before any request', async () => {
    const { w, f } = mountView()
    await pick(w, 'image/svg+xml', 10, 'a.svg')
    expect(w.find('[data-test="err-file"]').text()).toContain('SVG')
    expect(w.find('[data-test="upload"]').attributes('disabled')).toBeDefined()
    await pick(w, 'image/png', 2 * 1024 * 1024)
    expect(w.find('[data-test="err-file"]').text()).toContain('1 MB')
    await w.find('[data-test="upload"]').trigger('click')
    expect(f).not.toHaveBeenCalled()
  })

  it('uploads a valid file and updates the shared store', async () => {
    const { w, f, store } = mountView()
    f.mockResolvedValueOnce(jsonResponse({ hasLogo: true, logoVersion: 'v9' }))
    const file = await pick(w, 'image/png')
    expect(w.find('[data-test="err-file"]').exists()).toBe(false)
    await w.find('[data-test="upload"]').trigger('click')
    await flushPromises()
    expect(f.mock.calls[0]?.[0]).toBe('/api/admin/branding/logo')
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'PUT', body: file })
    expect(store.logoVersion).toBe('v9')
    expect(w.find('[data-test="preview"] [data-test="brand-logo"]').attributes('src')).toBe('/api/branding/logo?v=v9')
    expect(w.find('[data-test="upload"]').attributes('disabled')).toBeDefined()
    expect(notify.success).toHaveBeenCalledWith('Logo subido')
  })

  it('shows the server error when the upload is rejected', async () => {
    const { w, f } = mountView()
    f.mockResolvedValueOnce(jsonResponse({ type: 'about:blank', title: 'x', status: 422, detail: 'Imagen inválida' }, 422))
    await pick(w, 'image/png')
    await w.find('[data-test="upload"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-test="error"]').text()).toBe('Imagen inválida')
    expect(notify.success).not.toHaveBeenCalled()
  })

  it('removes the logo only after confirmation', async () => {
    const { w, f, store } = mountView({ hasLogo: true, logoVersion: 'v1' })
    f.mockResolvedValueOnce(new Response(null, { status: 204 }))
    notify.confirm.mockResolvedValueOnce(false)
    await w.find('[data-test="remove"]').trigger('click')
    await flushPromises()
    expect(f).not.toHaveBeenCalled()
    expect(notify.success).not.toHaveBeenCalled()
    await w.find('[data-test="remove"]').trigger('click')
    await flushPromises()
    expect(notify.confirm).toHaveBeenLastCalledWith(expect.objectContaining({ danger: true }))
    expect(notify.success).toHaveBeenCalledWith('Logo eliminado')
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'DELETE' })
    expect(store.hasLogo).toBe(false)
    expect(w.find('[data-test="preview"] [data-test="brand-text"]').exists()).toBe(true)
  })

  it('disables remove when there is no logo', () => {
    const { w } = mountView()
    expect(w.find('[data-test="remove"]').attributes('disabled')).toBeDefined()
  })

  it('validates the site name and saves a valid one', async () => {
    const { w, f, store } = mountView()
    const input = w.find('[data-test="name"]')
    await input.setValue('   ')
    expect(w.find('[data-test="err-name"]').exists()).toBe(true)
    expect(w.find('[data-test="save-name"]').attributes('disabled')).toBeDefined()
    await input.setValue('a'.repeat(41))
    expect(w.find('[data-test="save-name"]').attributes('disabled')).toBeDefined()
    f.mockResolvedValueOnce(jsonResponse({ siteName: 'Mi Liga', hasLogo: false, logoVersion: null }))
    await input.setValue('  Mi Liga ')
    await w.find('[data-test="save-name"]').trigger('click')
    await flushPromises()
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'PUT', body: '{"siteName":"Mi Liga"}' })
    expect(store.siteName).toBe('Mi Liga')
    expect(notify.success).toHaveBeenCalledWith('Nombre del sitio guardado')
  })
})
