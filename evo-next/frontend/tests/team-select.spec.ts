import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import TeamSelect from '@/components/TeamSelect.vue'
import type { TeamPick } from '@/api/profileTypes'

const teams: TeamPick[] = [
  { index: 0, name: 'Bolivia', abbr: 'BOL' },
  { index: 1, name: 'Boca', abbr: 'BOC' },
]

describe('TeamSelect', () => {
  it('lists renamed team names as returned by the teams endpoint', () => {
    const w = mount(TeamSelect, { props: { teams, modelValue: null, usedIndexes: [], label: 'Equipo favorito 1' } })
    expect(w.findAll('option').map((o) => o.text())).toEqual(['Sin equipo', 'BOL Bolivia', 'BOC Boca'])
  })

  it('gives the filter and the select accessible names and wires the error', () => {
    const w = mount(TeamSelect, { props: { teams, modelValue: null, usedIndexes: [], label: 'Equipo favorito 2', invalid: true, describedby: 'err-teams' } })
    expect(w.find('[data-test="team-filter"]').attributes('aria-label')).toBe('Filtrar Equipo favorito 2')
    const select = w.find('[data-test="team"]')
    expect(select.attributes('aria-label')).toBe('Equipo favorito 2')
    expect(select.attributes('aria-invalid')).toBe('true')
    expect(select.attributes('aria-describedby')).toBe('err-teams')
  })
})
