import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import LobbyForm from '@/components/LobbyForm.vue'
import { lobby } from './fixtures'

describe('LobbyForm', () => {
  it('rejects an empty name and a name over 48 chars', async () => {
    const w = mount(LobbyForm)
    await w.find('[data-test="name"]').setValue('   ')
    await w.find('form').trigger('submit')
    expect(w.find('[data-test="err-name"]').exists()).toBe(true)
    await w.find('[data-test="name"]').setValue('x'.repeat(49))
    await w.find('form').trigger('submit')
    expect(w.find('[data-test="err-name"]').exists()).toBe(true)
    expect(w.emitted('save')).toBeUndefined()
    await w.find('[data-test="name"]').setValue('x'.repeat(48))
    await w.find('form').trigger('submit')
    expect(w.emitted('save')).toHaveLength(1)
  })

  it('shows division checkboxes only for Restringido and requires one', async () => {
    const w = mount(LobbyForm)
    expect(w.find('[data-test="divisions"]').exists()).toBe(false)
    await w.find('[data-test="type"]').setValue('restricted')
    expect(w.findAll('[data-test^="div-"]')).toHaveLength(5)
    await w.find('[data-test="name"]').setValue('Elite')
    await w.find('form').trigger('submit')
    expect(w.find('[data-test="err-type"]').exists()).toBe(true)
    expect(w.emitted('save')).toBeUndefined()
  })

  it('emits a canonical type string and the flags', async () => {
    const w = mount(LobbyForm)
    await w.find('[data-test="name"]').setValue(' Elite ')
    await w.find('[data-test="type"]').setValue('restricted')
    await w.find('[data-test="div-1"]').setValue(true)
    await w.find('[data-test="div-A"]').setValue(true)
    await w.find('[data-test="show-matches"]').setValue(false)
    await w.find('[data-test="check-hash"]').setValue(true)
    await w.find('form').trigger('submit')
    expect(w.emitted('save')?.[0]).toEqual([{ name: 'Elite', type: 'A,1', showMatches: false, checkRosterHash: true }])
  })

  it('preloads an existing lobby and emits open/noStats without divisions', async () => {
    const w = mount(LobbyForm, { props: { lobby: lobby(1, 1, { name: 'Libre', type: 'noStats' }) } })
    expect((w.find('[data-test="type"]').element as HTMLSelectElement).value).toBe('noStats')
    await w.find('form').trigger('submit')
    expect(w.emitted('save')?.[0]?.[0]).toMatchObject({ name: 'Libre', type: 'noStats' })
    const r = mount(LobbyForm, { props: { lobby: lobby(2, 2, { type: '3B,2' }) } })
    expect((r.find('[data-test="div-3B"]').element as HTMLInputElement).checked).toBe(true)
    expect((r.find('[data-test="div-A"]').element as HTMLInputElement).checked).toBe(false)
  })

  it('shows the server error inline', () => {
    const w = mount(LobbyForm, { props: { error: 'Nombre duplicado' } })
    expect(w.find('[data-test="err-form"]').text()).toBe('Nombre duplicado')
  })
})
