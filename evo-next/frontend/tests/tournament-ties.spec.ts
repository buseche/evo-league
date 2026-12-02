import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import BracketView from '@/components/BracketView.vue'
import PodiumCard from '@/components/PodiumCard.vue'
import TieCard from '@/components/TieCard.vue'
import { priorGoals, tieSettled } from '@/utils/tournament'
import { tMatch, tie } from './fixtures'

const names = { 1: 'P1', 2: 'P2', 3: 'P3', 4: 'P4' }
const ko = (id: number, over = {}) => tMatch(id, { stage: 'knockout', groupLabel: null, ...over })

// P1 beats P2 on penalties after 1-1 and 0-0... aggregate level.
const level = () => [
  ko(1, { leg: 1, homeEntryId: 1, awayEntryId: 2, homeScore: 1, awayScore: 1, status: 'played' }),
  ko(2, { leg: 2, homeEntryId: 2, awayEntryId: 1, homeScore: 0, awayScore: 0, status: 'played', winnerEntryId: 1 }),
]

describe('TieCard', () => {
  it('shows the aggregate and each leg in tie orientation', () => {
    const legs = [
      ko(1, { leg: 1, homeEntryId: 1, awayEntryId: 2, homeScore: 2, awayScore: 1, status: 'played' }),
      ko(2, { leg: 2, homeEntryId: 2, awayEntryId: 1, homeScore: 0, awayScore: 1, status: 'played', winnerEntryId: 1 }),
    ]
    const w = mount(TieCard, { props: { tie: tie(legs), names } })
    const scores = w.findAll('[data-test="tie-aggregate"]').map((n) => n.text())
    expect(scores).toEqual(['3', '1'])
    const legsText = w.findAll('[data-test="tie-leg"]').map((n) => n.text())
    expect(legsText).toEqual(['Ida 2 - 1', 'Vuelta 1 - 0'])
    expect(w.find('.winner').text()).toContain('P1')
    expect(w.find('[data-test="tie-penalties"]').exists()).toBe(false)
  })

  it('marks a level aggregate decided on penalties', () => {
    const w = mount(TieCard, { props: { tie: tie(level()), names } })
    expect(w.find('[data-test="tie-penalties"]').text()).toContain('penales')
    expect(w.find('.winner').text()).toContain('P1')
  })

  it('shows unplayed legs as pending and no aggregate', () => {
    const legs = [ko(1, { leg: 1, homeEntryId: 1, awayEntryId: 2 }), ko(2, { leg: 2, homeEntryId: 2, awayEntryId: 1 })]
    const w = mount(TieCard, { props: { tie: tie(legs), names } })
    expect(w.findAll('[data-test="tie-aggregate"]').map((n) => n.text())).toEqual(['', ''])
    expect(w.findAll('[data-test="tie-leg"]').map((n) => n.text())).toEqual(['Ida vs', 'Vuelta vs'])
  })
})

describe('BracketView with two-legged ties', () => {
  it('renders each tie once with its legs', () => {
    const w = mount(BracketView, { props: { ties: [tie(level())], names } })
    expect(w.findAll('[data-test="bracket-match"]')).toHaveLength(1)
    expect(w.findAll('[data-test="tie-leg"]')).toHaveLength(2)
  })
})

describe('PodiumCard', () => {
  it('lists first, second and third place', () => {
    const w = mount(PodiumCard, { props: { podium: { first: 1, second: 2, third: 3 }, names } })
    expect(w.find('[data-test="podium-first"]').text()).toContain('P1')
    expect(w.find('[data-test="podium-second"]').text()).toContain('P2')
    expect(w.find('[data-test="podium-third"]').text()).toContain('P3')
  })

  it('omits an undecided third place', () => {
    const w = mount(PodiumCard, { props: { podium: { first: 1, second: 2, third: null }, names } })
    expect(w.find('[data-test="podium-third"]').exists()).toBe(false)
  })
})

describe('priorGoals', () => {
  const legs = level()
  it('is zero on the first leg', () => {
    expect(priorGoals(legs, legs[0]!)).toEqual({ home: 0, away: 0 })
  })
  it('sums earlier legs per side of the later leg', () => {
    const [l1, l2] = [
      ko(1, { leg: 1, homeEntryId: 1, awayEntryId: 2, homeScore: 3, awayScore: 1, status: 'played' }),
      ko(2, { leg: 2, homeEntryId: 2, awayEntryId: 1 }),
    ]
    expect(priorGoals([l1!, l2!], l2!)).toEqual({ home: 1, away: 3 })
  })
  it('is undefined while an earlier leg is unplayed', () => {
    const l1 = ko(1, { leg: 1 })
    const l2 = ko(2, { leg: 2, homeEntryId: 2, awayEntryId: 1 })
    expect(priorGoals([l1, l2], l2)).toBeUndefined()
  })
  it('also sums later played legs when correcting an earlier one', () => {
    const [l1, l2] = [
      ko(1, { leg: 1, homeEntryId: 1, awayEntryId: 2, homeScore: 0, awayScore: 0, status: 'played' }),
      ko(2, { leg: 2, homeEntryId: 2, awayEntryId: 1, homeScore: 1, awayScore: 3, status: 'played' }),
    ]
    expect(priorGoals([l1!, l2!], l1!)).toEqual({ home: 3, away: 1 })
  })
})

describe('tieSettled', () => {
  it('is true once every other leg is played, whatever the leg being edited', () => {
    const l1 = ko(1, { leg: 1, status: 'played', homeScore: 1, awayScore: 0 })
    const l2 = ko(2, { leg: 2, homeEntryId: 2, awayEntryId: 1, status: 'played', homeScore: 0, awayScore: 1 })
    expect(tieSettled([l1, l2], l1)).toBe(true)
    expect(tieSettled([l1, ko(3, { leg: 2 })], l1)).toBe(false)
    expect(tieSettled([l1], l1)).toBe(true)
  })
})
