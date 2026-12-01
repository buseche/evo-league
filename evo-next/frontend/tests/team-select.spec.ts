import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import TeamSelect from '@/components/TeamSelect.vue'
import type { PatchTeam } from '@/api/types'

const teams: PatchTeam[] = [
  { index: 0, name: 'Bolivia', abbr: 'BOL', kind: 'national', renamed: true },
  { index: 1, name: 'Boca', abbr: 'BOC', kind: 'club', renamed: false },
]

describe('TeamSelect', () => {
  it('lists renamed team names as returned by the teams endpoint', () => {
    const w = mount(TeamSelect, { props: { teams, modelValue: null, usedIndexes: [] } })
    expect(w.findAll('option').map((o) => o.text())).toEqual(['Sin equipo', 'BOL Bolivia', 'BOC Boca'])
  })
})
