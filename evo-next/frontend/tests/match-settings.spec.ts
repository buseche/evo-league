import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import MatchRow from '@/components/MatchRow.vue'
import { settingsEntries } from '@/utils/matchSettings'
import type { MatchSettings } from '@/api/types'
import { match } from './fixtures'

const settings = (over: Partial<MatchSettings> = {}): MatchSettings => ({
  durationSeconds: 754,
  matchTime: 1,
  timeLimit: 2,
  pauses: 3,
  condition: 4,
  injuries: 0,
  maxSubstitutions: 6,
  extraTime: 1,
  penalties: 0,
  timeOfDay: 1,
  season: 2,
  weather: 3,
  ...over,
})

const asMap = (s: MatchSettings) => Object.fromEntries(settingsEntries(s).map((e) => [e.label, e.value]))

describe('settingsEntries', () => {
  it('labels the verified enumerations', () => {
    const m = asMap(settings())
    expect(m['Duración real']).toBe('12:34')
    expect(m['Tiempo de partido']).toBe('10 minutos')
    expect(m['Prórroga']).toBe('Sí')
    expect(m['Penales']).toBe('Sí')
    expect(m['Lesiones']).toBe('Sí')
  })

  it('inverts the legacy yes/no for penalties and injuries but not for extra time', () => {
    const m = asMap(settings({ extraTime: 0, penalties: 1, injuries: 1 }))
    expect(m['Prórroga']).toBe('No')
    expect(m['Penales']).toBe('No')
    expect(m['Lesiones']).toBe('No')
  })

  it('keeps unverified values raw and unknown enum values as a question mark', () => {
    const m = asMap(settings({ matchTime: 9, extraTime: 7 }))
    expect(m['Tiempo de partido']).toBe('?')
    expect(m['Prórroga']).toBe('?')
    expect(m['Pausas']).toBe('3')
    expect(m['Límite de tiempo']).toBe('2')
    expect(m['Condición']).toBe('4')
    expect(m['Sustituciones máx.']).toBe('6')
    expect(m['Hora del día']).toBe('1')
    expect(m['Temporada']).toBe('2')
    expect(m['Clima']).toBe('3')
  })
})

describe('MatchRow settings', () => {
  const mountRow = (m = match(1)) =>
    mount(MatchRow, { props: { match: m }, attachTo: document.createElement('tbody') })

  it('renders an expandable details block when settings exist', () => {
    const w = mountRow(match(1, { settings: settings() }))
    const d = w.find('details[data-test="match-settings"]')
    expect(d.exists()).toBe(true)
    expect(d.find('summary').text()).toContain('Configuración')
    expect(d.text()).toContain('10 minutos')
    expect(d.text()).toContain('12:34')
  })

  it('renders no settings block when the match has none', () => {
    const w = mountRow(match(1, { settings: null }))
    expect(w.find('[data-test="match-settings"]').exists()).toBe(false)
  })

  it('shows the chosen teams and falls back to player names without team data', () => {
    const w = mountRow(match(1, { homeTeam: null, awayTeam: 'Chile', homePlayers: ['ike', 'zed'] }))
    const names = w.findAll('strong').map((n) => n.text())
    expect(names).toEqual(['ike, zed', 'Chile'])
    const empty = mountRow(match(2, { homeTeam: null, awayTeam: null, homePlayers: [], awayPlayers: [] }))
    expect(empty.findAll('strong').map((n) => n.text())).toEqual(['-', '-'])
  })
})
