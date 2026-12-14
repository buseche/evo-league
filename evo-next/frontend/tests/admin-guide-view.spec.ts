import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { notify, resetNotify } from './notifyMock'
import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import AdminGuideView from '@/views/AdminGuideView.vue'
import { useGuideStore } from '@/stores/guide'
import { validateGuideBody, validateGuideImage, validateGuideTitle } from '@/utils/guide'
import { jsonResponse } from './fixtures'

vi.mock('@/composables/useNotify', async () => (await import('./notifyMock')).notifyModule())

async function mountView(initial = { title: 'Guía', body: 'hola' }) {
  const f = vi.fn()
  vi.stubGlobal('fetch', f)
  const pinia = createPinia()
  setActivePinia(pinia)
  const store = useGuideStore()
  Object.assign(store, initial, { loaded: true })
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/', component: { template: '<div />' } }] })
  const w = mount(AdminGuideView, { global: { plugins: [pinia, router] }, attachTo: document.body })
  await flushPromises()
  return { w, f, store }
}

const file = (type: string, size = 10, name = 'mapa.png') => new File([new Uint8Array(size)], name, { type })

async function pick(w: Awaited<ReturnType<typeof mountView>>['w'], f: File) {
  const input = w.find('[data-test="image-file"]')
  Object.defineProperty(input.element, 'files', { value: [f], configurable: true })
  await input.trigger('change')
  await flushPromises()
}

enableAutoUnmount(afterEach)

beforeEach(() => {
  vi.unstubAllGlobals()
  resetNotify()
  document.body.innerHTML = ''
})

describe('guide validators', () => {
  it('validates title, body and image', () => {
    expect(validateGuideTitle(' ')).not.toBeNull()
    expect(validateGuideTitle('a'.repeat(80))).toBeNull()
    expect(validateGuideTitle('a'.repeat(81))).not.toBeNull()
    expect(validateGuideBody('a'.repeat(100_000))).toBeNull()
    expect(validateGuideBody('a'.repeat(100_001))).not.toBeNull()
    expect(validateGuideImage({ type: 'image/webp', size: 2 * 1024 * 1024 })).toBeNull()
    expect(validateGuideImage({ type: 'image/svg+xml', size: 5 })).toContain('Formato')
    expect(validateGuideImage({ type: 'image/png', size: 2 * 1024 * 1024 + 1 })).toContain('2 MB')
  })
})

describe('AdminGuideView', () => {
  it('starts with save disabled and enables it on a valid change', async () => {
    const { w } = await mountView()
    expect(w.find('[data-test="save"]').attributes('disabled')).toBeDefined()
    await w.find('[data-test="body"]').setValue('hola mundo')
    expect(w.find('[data-test="save"]').attributes('disabled')).toBeUndefined()
    expect(w.find('[data-test="dirty"]').exists()).toBe(true)
  })

  it('disables save for an invalid title', async () => {
    const { w } = await mountView()
    await w.find('[data-test="title"]').setValue('  ')
    expect(w.find('[data-test="err-title"]').exists()).toBe(true)
    expect(w.find('[data-test="save"]').attributes('disabled')).toBeDefined()
  })

  it('renders a live sanitized preview', async () => {
    const { w } = await mountView()
    await w.find('[data-test="body"]').setValue('# Título\n\n<script>x</script>')
    const html = w.find('[data-test="preview"]').html()
    expect(html).toContain('<h1')
    expect(html).not.toContain('<script')
  })

  it('saves and notifies', async () => {
    const { w, f, store } = await mountView()
    f.mockResolvedValueOnce(jsonResponse({ title: 'Nueva', body: 'hola', updatedAt: 'now' }))
    await w.find('[data-test="title"]').setValue(' Nueva ')
    await w.find('[data-test="save"]').trigger('click')
    await flushPromises()
    expect(f.mock.calls[0]?.[1]).toMatchObject({ method: 'PUT', body: '{"title":"Nueva","body":"hola"}' })
    expect(store.title).toBe('Nueva')
    expect(notify.success).toHaveBeenCalledWith('Guía guardada')
    expect(w.find('[data-test="save"]').attributes('disabled')).toBeDefined()
  })

  it('shows the server error and keeps the draft when saving fails', async () => {
    const { w, f } = await mountView()
    f.mockResolvedValueOnce(jsonResponse({ type: 'about:blank', title: 'x', status: 403, detail: 'Sin permiso' }, 403))
    await w.find('[data-test="body"]').setValue('cambio')
    await w.find('[data-test="save"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-test="error"]').text()).toBe('Sin permiso')
    expect((w.find('[data-test="body"]').element as HTMLTextAreaElement).value).toBe('cambio')
    expect(notify.success).not.toHaveBeenCalled()
  })

  it('applies toolbar formatting to the selection', async () => {
    const { w } = await mountView({ title: 'Guía', body: 'hola mundo' })
    const el = w.find('[data-test="body"]').element as HTMLTextAreaElement
    el.setSelectionRange(0, 4)
    await w.find('[data-test="tb-bold"]').trigger('click')
    await flushPromises()
    expect(el.value).toBe('**hola** mundo')
    await w.find('[data-test="tb-list"]').trigger('click')
    await flushPromises()
    expect(el.value.startsWith('- ')).toBe(true)
  })

  it('blocks invalid images before any request', async () => {
    const { w, f } = await mountView()
    await pick(w, file('image/svg+xml', 10, 'a.svg'))
    expect(w.find('[data-test="img-error"]').text()).toContain('Formato')
    await pick(w, file('image/png', 2 * 1024 * 1024 + 1))
    expect(w.find('[data-test="img-error"]').text()).toContain('2 MB')
    expect(f).not.toHaveBeenCalled()
  })

  it('uploads a picked image and inserts markdown at the cursor', async () => {
    const { w, f } = await mountView({ title: 'Guía', body: 'ab' })
    f.mockResolvedValueOnce(jsonResponse({ id: 9, url: '/api/guide/images/9' }))
    const el = w.find('[data-test="body"]').element as HTMLTextAreaElement
    el.setSelectionRange(1, 1)
    await pick(w, file('image/png'))
    expect(f.mock.calls[0]?.[0]).toBe('/api/admin/guide/images')
    expect(el.value).toBe('a![mapa](/api/guide/images/9)b')
    expect(w.find('[data-test="preview"] img').attributes('src')).toBe('/api/guide/images/9')
  })

  it('uploads an image pasted into the textarea', async () => {
    const { w, f } = await mountView({ title: 'Guía', body: '' })
    f.mockResolvedValueOnce(jsonResponse({ id: 4, url: '/api/guide/images/4' }))
    const pasted = file('image/png', 10, 'image.png')
    await w.find('[data-test="body"]').trigger('paste', { clipboardData: { files: [pasted] } })
    await flushPromises()
    expect((w.find('[data-test="body"]').element as HTMLTextAreaElement).value).toContain('(/api/guide/images/4)')
  })

  it('uploads an image dropped into the textarea', async () => {
    const { w, f } = await mountView({ title: 'Guía', body: '' })
    f.mockResolvedValueOnce(jsonResponse({ id: 5, url: '/api/guide/images/5' }))
    await w.find('[data-test="body"]').trigger('drop', { dataTransfer: { files: [file('image/jpeg', 10, 'foto.jpg')] } })
    await flushPromises()
    expect((w.find('[data-test="body"]').element as HTMLTextAreaElement).value).toContain('![foto](/api/guide/images/5)')
  })

  it('shows the server error when an upload is rejected', async () => {
    const { w, f } = await mountView()
    f.mockResolvedValueOnce(jsonResponse({ type: 'about:blank', title: 'x', status: 422, detail: 'Imagen inválida' }, 422))
    await pick(w, file('image/png'))
    expect(w.find('[data-test="img-error"]').text()).toBe('Imagen inválida')
  })

  it('toggles the markdown help and the narrow-screen tabs', async () => {
    const { w } = await mountView()
    expect(w.find('[data-test="help"]').exists()).toBe(false)
    await w.find('[data-test="help-toggle"]').trigger('click')
    expect(w.find('[data-test="help"]').exists()).toBe(true)
    await w.find('[data-test="tab-preview"]').trigger('click')
    expect(w.find('[data-test="edit-pane"]').classes()).toContain('d-none')
    expect(w.find('[data-test="preview-pane"]').classes()).not.toContain('d-none')
  })

  it('asks for confirmation before leaving with unsaved changes', async () => {
    const { w } = await mountView()
    await w.find('[data-test="body"]').setValue('cambio')
    const ev = new Event('beforeunload', { cancelable: true })
    window.dispatchEvent(ev)
    expect(ev.defaultPrevented).toBe(true)
    w.unmount()
    const ev2 = new Event('beforeunload', { cancelable: true })
    window.dispatchEvent(ev2)
    expect(ev2.defaultPrevented).toBe(false)
  })
})
