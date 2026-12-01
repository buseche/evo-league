import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import StandingsTable from '@/components/StandingsTable.vue'
import BracketView from '@/components/BracketView.vue'
import ScoreEditor from '@/components/ScoreEditor.vue'
import { standing, tMatch } from './fixtures'

const names = { 1: 'P1', 2: 'P2', 3: 'P3', 4: 'P4' }

describe('StandingsTable', () => {
  it('highlights the first N rows as qualifiers', () => {
    const rows = [1, 2, 3, 4].map((i) => standing(i, i))
    const w = mount(StandingsTable, { props: { rows, names, qualifiers: 2 } })
    const trs = w.findAll('[data-test="standing-row"]')
    expect(trs.map((r) => r.classes('qualified'))).toEqual([true, true, false, false])
    expect(trs[0]?.text()).toContain('P1')
  })
})

describe('BracketView', () => {
  const matches = [
    tMatch(1, { stage: 'knockout', round: 1, slot: 1, homeEntryId: 1, awayEntryId: 2, homeScore: 2, awayScore: 0, winnerEntryId: 1, status: 'played' }),
    tMatch(2, { stage: 'knockout', round: 1, slot: 2, homeEntryId: 3, awayEntryId: 4 }),
    tMatch(3, { stage: 'knockout', round: 2, slot: 1, homeEntryId: 1, awayEntryId: null }),
  ]

  it('renders one column per round with labels and winner highlight', () => {
    const w = mount(BracketView, { props: { matches, names } })
    const cols = w.findAll('[data-test="bracket-round"]')
    expect(cols).toHaveLength(2)
    expect(cols[0]?.text()).toContain('Semifinales')
    expect(cols[1]?.text()).toContain('Final')
    expect(cols[1]?.text()).toContain('Por definir')
    expect(w.findAll('.winner')).toHaveLength(1)
    expect(w.find('.winner').text()).toContain('P1')
  })
})

describe('ScoreEditor', () => {
  async function fill(w: ReturnType<typeof mount>, h: string, a: string) {
    await w.find('[data-test="home-score"]').setValue(h)
    await w.find('[data-test="away-score"]').setValue(a)
  }

  it('rejects negative and non-integer scores', async () => {
    const w = mount(ScoreEditor, { props: { match: tMatch(1), names } })
    await fill(w, '-1', '2')
    await w.find('form').trigger('submit')
    expect(w.find('[data-test="score-error"]').exists()).toBe(true)
    expect(w.emitted('save')).toBeUndefined()
    await fill(w, '1.5', '2')
    await w.find('form').trigger('submit')
    expect(w.emitted('save')).toBeUndefined()
  })

  it('emits a valid group score, draws allowed', async () => {
    const w = mount(ScoreEditor, { props: { match: tMatch(1), names } })
    await fill(w, '1', '1')
    expect(w.find('[data-test="penalties"]').exists()).toBe(false)
    await w.find('form').trigger('submit')
    expect(w.emitted('save')?.[0]).toEqual([{ homeScore: 1, awayScore: 1 }])
  })

  it('requires penalties on knockout draws', async () => {
    const w = mount(ScoreEditor, { props: { match: tMatch(1, { stage: 'knockout' }), names } })
    await fill(w, '2', '2')
    expect(w.find('[data-test="penalties"]').exists()).toBe(true)
    await w.find('form').trigger('submit')
    expect(w.emitted('save')).toBeUndefined()
    await w.find('[data-test="penalties"]').setValue('away')
    await w.find('form').trigger('submit')
    expect(w.emitted('save')?.[0]).toEqual([{ homeScore: 2, awayScore: 2, penaltiesWinner: 'away' }])
  })

  it('disables saving when a side is not yet defined and shows source badge', () => {
    const w = mount(ScoreEditor, { props: { match: tMatch(1, { awayEntryId: null, source: 'manual' }), names } })
    expect(w.find('[data-test="save"]').attributes('disabled')).toBeDefined()
    expect(w.find('[data-test="source"]').text()).toBe('manual')
  })
})
