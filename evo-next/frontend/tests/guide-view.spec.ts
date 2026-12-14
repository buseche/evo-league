import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import GuideView from '@/views/GuideView.vue'
import { useAuthStore } from '@/stores/auth'
import { jsonResponse } from './fixtures'

async function mountView(guide: { title: string; body: string; updatedAt: string | null } | 'error', permissions: string[] = []) {
  const f = vi.fn()
  f.mockResolvedValueOnce(guide === 'error' ? jsonResponse({ type: 'about:blank', title: 'x', status: 500, detail: 'Caído' }, 500) : jsonResponse(guide))
  vi.stubGlobal('fetch', f)
  const pinia = createPinia()
  setActivePinia(pinia)
  useAuthStore().user = { id: 1, name: 'a', isAdmin: false, roles: [], permissions }
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/', component: { template: '<div />' } }, { path: '/admin/guide', component: { template: '<div />' } }] })
  const w = mount(GuideView, { global: { plugins: [pinia, router] } })
  await flushPromises()
  return w
}

beforeEach(() => vi.unstubAllGlobals())

describe('GuideView', () => {
  it('renders the title and sanitized markdown', async () => {
    const w = await mountView({ title: 'Cómo jugar', body: '## Reglas\n\n<script>alert(1)</script>\n\n**ok**', updatedAt: null })
    expect(w.find('[data-test="title"]').text()).toBe('Cómo jugar')
    const html = w.find('[data-test="content"]').html()
    expect(html).toContain('<h2')
    expect(html).toContain('<strong>ok</strong>')
    expect(html).not.toContain('<script')
    expect(w.find('[data-test="edit-link"]').exists()).toBe(false)
  })

  it('shows the empty state without an edit link for regular users', async () => {
    const w = await mountView({ title: 'Guía', body: '', updatedAt: null })
    expect(w.find('[data-test="empty"]').exists()).toBe(true)
    expect(w.find('[data-test="edit-link"]').exists()).toBe(false)
  })

  it('offers the editor to guide managers when empty', async () => {
    const w = await mountView({ title: 'Guía', body: '', updatedAt: null }, ['guide.manage'])
    expect(w.find('[data-test="edit-link"]').attributes('href')).toBe('/admin/guide')
  })

  it('shows the error when loading fails', async () => {
    const w = await mountView('error')
    expect(w.find('[data-test="error"]').text()).toBe('Caído')
  })
})
