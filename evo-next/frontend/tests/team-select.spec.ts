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
    const w = mount(TeamSelect, { props: { teams, modelValue: null, usedIndexes: [] } })
    expect(w.findAll('option').map((o) => o.text())).toEqual(['Sin equipo', 'BOL Bolivia', 'BOC Boca'])
  })
})
