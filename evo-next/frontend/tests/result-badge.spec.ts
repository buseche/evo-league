import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import ResultBadge from '@/components/ResultBadge.vue'

describe('ResultBadge', () => {
  it.each([
    ['W', 'badge-success'],
    ['D', 'badge-warning'],
    ['L', 'badge-danger'],
  ] as const)('renders %s with %s', (result, cls) => {
    const w = mount(ResultBadge, { props: { result } })
    expect(w.text()).toBe(result)
    expect(w.classes()).toContain(cls)
  })
})
