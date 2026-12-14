import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import StandingsTable from '@/components/StandingsTable.vue'
import FixtureList from '@/components/FixtureList.vue'
import { entryEmblems } from '@/utils/tournament'
import BracketView from '@/components/BracketView.vue'
import ScoreEditor from '@/components/ScoreEditor.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import { standing, tMatch, tie } from './fixtures'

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
  const m1 = tMatch(1, { stage: 'knockout', round: 1, slot: 1, homeEntryId: 1, awayEntryId: 2, homeScore: 2, awayScore: 0, winnerEntryId: 1, status: 'played' })
  const m2 = tMatch(2, { stage: 'knockout', round: 1, slot: 2, homeEntryId: 3, awayEntryId: 4 })
  const m3 = tMatch(3, { stage: 'knockout', round: 2, slot: 1, homeEntryId: 1, awayEntryId: null })
  const ties = [tie([m1]), tie([m2]), tie([m3])]

  it('renders one column per round with labels and winner highlight', () => {
    const w = mount(BracketView, { props: { ties, names } })
    const cols = w.findAll('[data-test="bracket-round"]')
    expect(cols).toHaveLength(2)
    expect(cols[0]?.text()).toContain('Semifinales')
    expect(cols[1]?.text()).toContain('Final')
    expect(cols[1]?.text()).toContain('Por definir')
    expect(w.findAll('.winner')).toHaveLength(1)
    expect(w.find('.winner').text()).toContain('P1')
  })

  it('single-leg ties show no leg breakdown', () => {
    const w = mount(BracketView, { props: { ties, names } })
    expect(w.find('[data-test="tie-legs"]').exists()).toBe(false)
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

  describe('legs', () => {
    const leg2 = (over = {}) => tMatch(2, { stage: 'knockout', leg: 2, homeEntryId: 2, awayEntryId: 1, ...over })

    it('never asks for penalties on the first leg of a two-legged tie', async () => {
      const w = mount(ScoreEditor, { props: { match: tMatch(1, { stage: 'knockout' }), names, totalLegs: 2 } })
      await fill(w, '1', '1')
      expect(w.find('[data-test="penalties"]').exists()).toBe(false)
      expect(w.find('[data-test="leg-label"]').text()).toBe('Ida')
      await w.find('form').trigger('submit')
      expect(w.emitted('save')?.[0]).toEqual([{ homeScore: 1, awayScore: 1 }])
    })

    it('asks for penalties on the second leg only when the aggregate is level', async () => {
      // Leg 1 ended 2 (P1) - 1 (P2); leg 2 home is P2.
      const w = mount(ScoreEditor, { props: { match: leg2(), names, totalLegs: 2, previous: { home: 1, away: 2 }, tieSettled: true } })
      expect(w.find('[data-test="leg-label"]').text()).toBe('Vuelta')
      await fill(w, '1', '0')
      expect(w.find('[data-test="penalties"]').exists()).toBe(true)
      await fill(w, '0', '0')
      expect(w.find('[data-test="penalties"]').exists()).toBe(false)
      await w.find('form').trigger('submit')
      expect(w.emitted('save')?.[0]).toEqual([{ homeScore: 0, awayScore: 0 }])
    })

    it('a level second leg with a decisive aggregate sends no penalties', async () => {
      const w = mount(ScoreEditor, { props: { match: leg2(), names, totalLegs: 2, previous: { home: 0, away: 3 } } })
      await fill(w, '2', '2')
      expect(w.find('[data-test="penalties"]').exists()).toBe(false)
    })

    it('requires the penalties winner on a level aggregate', async () => {
      const w = mount(ScoreEditor, { props: { match: leg2(), names, totalLegs: 2, previous: { home: 1, away: 2 }, tieSettled: true } })
      await fill(w, '1', '0')
      await w.find('form').trigger('submit')
      expect(w.emitted('save')).toBeUndefined()
      await w.find('[data-test="penalties"]').setValue('home')
      await w.find('form').trigger('submit')
      expect(w.emitted('save')?.[0]).toEqual([{ homeScore: 1, awayScore: 0, penaltiesWinner: 'home' }])
    })

    it('offers penalties when correcting leg 1 once leg 2 is already played', async () => {
      // Leg 2 ended 1 (P2) - 2 (P1); correcting leg 1 to 1-0 for P1 levels the aggregate at 3-... via others.
      const w = mount(ScoreEditor, {
        props: { match: tMatch(1, { stage: 'knockout', homeScore: 2, awayScore: 0, status: 'played' }), names, totalLegs: 2, previous: { home: 2, away: 1 }, tieSettled: true },
      })
      await fill(w, '0', '1')
      expect(w.find('[data-test="penalties"]').exists()).toBe(true)
      await fill(w, '2', '0')
      expect(w.find('[data-test="penalties"]').exists()).toBe(false)
    })

    it('keeps hiding penalties on leg 1 while leg 2 is unplayed', async () => {
      const w = mount(ScoreEditor, { props: { match: tMatch(1, { stage: 'knockout' }), names, totalLegs: 2, previous: { home: 0, away: 0 }, tieSettled: false } })
      await fill(w, '1', '1')
      expect(w.find('[data-test="penalties"]').exists()).toBe(false)
    })

    it('prefills the stored penalties winner on a level tie and names the players', () => {
      const m = tMatch(1, { stage: 'knockout', homeScore: 1, awayScore: 1, status: 'played', winnerEntryId: 2 })
      const w = mount(ScoreEditor, { props: { match: m, names, tieWinnerId: 2 } })
      const select = w.find('[data-test="penalties"]')
      expect((select.element as HTMLSelectElement).value).toBe('away')
      expect(select.text()).toContain('Gana P1')
      expect(select.text()).toContain('Gana P2')
      expect(select.attributes('aria-label')).toContain('P1')
    })

    it('does not prefill when the stored result was decided by score', async () => {
      const m = tMatch(1, { stage: 'knockout', homeScore: 2, awayScore: 0, status: 'played', winnerEntryId: 1 })
      const w = mount(ScoreEditor, { props: { match: m, names, tieWinnerId: 1 } })
      await fill(w, '1', '1')
      expect((w.find('[data-test="penalties"]').element as HTMLSelectElement).value).toBe('')
    })

    it('labels score inputs with leg and team names', () => {
      const w = mount(ScoreEditor, { props: { match: leg2(), names, totalLegs: 2, previous: { home: 0, away: 0 } } })
      expect(w.find('[data-test="home-score"]').attributes('aria-label')).toBe('Vuelta: goles de P2')
      expect(w.find('[data-test="away-score"]').attributes('aria-label')).toBe('Vuelta: goles de P1')
    })

    it('blocks the second leg until the first one is played', () => {
      const w = mount(ScoreEditor, { props: { match: leg2(), names, totalLegs: 2 } })
      expect(w.find('[data-test="save"]').attributes('disabled')).toBeDefined()
    })

    it('treats a drawn third-place match like a single-leg knockout', async () => {
      const w = mount(ScoreEditor, { props: { match: tMatch(1, { stage: 'third_place' }), names } })
      await fill(w, '1', '1')
      expect(w.find('[data-test="penalties"]').exists()).toBe(true)
    })

    it('does not ask for penalties in a final league', async () => {
      const w = mount(ScoreEditor, { props: { match: tMatch(1, { stage: 'final_league' }), names } })
      await fill(w, '1', '1')
      expect(w.find('[data-test="penalties"]').exists()).toBe(false)
      expect(w.find('[data-test="leg-label"]').exists()).toBe(false)
    })
  })

  it('disables saving when a side is not yet defined and shows source badge', () => {
    const w = mount(ScoreEditor, { props: { match: tMatch(1, { awayEntryId: null, source: 'manual' }), names } })
    expect(w.find('[data-test="save"]').attributes('disabled')).toBeDefined()
    expect(w.find('[data-test="source"]').text()).toBe('manual')
  })
})

describe('StatusBadge', () => {
  it('labels the final league phase', () => {
    const w = mount(StatusBadge, { props: { status: 'final_league' } })
    expect(w.text()).toBe('Liguilla final')
  })
})

describe('emblems in tournament views', () => {
  const emblems = { 1: { patchId: 9, teamIndex: 3, version: 'abc' } }
  const teams = { 1: 'Boca' }

  it('StandingsTable shows the emblem only for entries that have one', () => {
    const rows = [1, 2].map((i) => standing(i, i))
    const w = mount(StandingsTable, { props: { rows, names, teams, emblems, qualifiers: 1 } })
    const trs = w.findAll('[data-test="standing-row"]')
    expect(trs[0]?.find('img').attributes('src')).toBe('/api/patches/9/teams/3/emblem?v=abc')
    expect(trs[0]?.find('img').attributes('alt')).toBe('Escudo de Boca')
    expect(trs[1]?.find('img').exists()).toBe(false)
  })

  it('FixtureList and BracketView render emblems when provided and none otherwise', () => {
    const m = tMatch(1, { stage: 'knockout', round: 1, slot: 1, homeEntryId: 1, awayEntryId: 2, status: 'played', homeScore: 1, awayScore: 0, winnerEntryId: 1 })
    const fx = mount(FixtureList, { props: { matches: [m], names, teams, emblems } })
    expect(fx.findAll('img')).toHaveLength(1)
    const br = mount(BracketView, { props: { ties: [tie([m])], names, teams, emblems } })
    expect(br.findAll('img')).toHaveLength(1)
    const bare = mount(BracketView, { props: { ties: [tie([m])], names } })
    expect(bare.find('img').exists()).toBe(false)
  })

  it('entryEmblems needs a patch and a versioned team', () => {
    const e = { id: 1, playerId: 1, playerName: 'a', groupLabel: null, seed: null, teamIndex: 3, teamName: 'B', emblemVersion: 'v' }
    expect(entryEmblems(9, [e, { ...e, id: 2, emblemVersion: null }, { ...e, id: 3, teamIndex: null }])).toEqual({ 1: { patchId: 9, teamIndex: 3, version: 'v' } })
    expect(entryEmblems(null, [e])).toEqual({})
  })
})
