import { describe, expect, it } from 'vitest'
import { formatCents, parsePositiveYuanToCents, parseYuanToCents } from './money'

describe('money utils', () => {
  it('formats integer cents without floating point artifacts', () => {
    expect(formatCents(123456)).toBe('¥1,234.56')
    expect(formatCents(-50)).toBe('-¥0.50')
    expect(formatCents(0)).toBe('¥0.00')
  })

  it('parses yuan strings into integer cents', () => {
    expect(parseYuanToCents('100')).toBe(10000)
    expect(parseYuanToCents('100.5')).toBe(10050)
    expect(parseYuanToCents('0.01')).toBe(1)
    expect(parseYuanToCents('1,234.56')).toBe(123456)
    expect(parseYuanToCents('-12.30')).toBe(-1230)
  })

  it('rejects invalid or over-limit amounts', () => {
    expect(parseYuanToCents('')).toBeNull()
    expect(parseYuanToCents('1.234')).toBeNull()
    expect(parseYuanToCents('abc')).toBeNull()
    expect(parseYuanToCents('1000000.01')).toBeNull()
    expect(parsePositiveYuanToCents('0')).toBeNull()
    expect(parsePositiveYuanToCents('-1')).toBeNull()
  })
})
