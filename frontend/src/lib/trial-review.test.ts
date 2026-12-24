import { describe, expect, it } from 'vitest'

import { formatAverageRating } from './trial-review'

describe('formatAverageRating', () => {
  it('小数第1位に四捨五入する', () => {
    expect(formatAverageRating(3.6666)).toBe('3.7')
    expect(formatAverageRating(3.64)).toBe('3.6')
  })

  it('二進数で .x5 に届かない値も、半分は切り上げる', () => {
    expect(formatAverageRating(1.45)).toBe('1.5')
    expect(formatAverageRating(4.35)).toBe('4.4')
  })

  it('整数は小数第1位まで表示する', () => {
    expect(formatAverageRating(4)).toBe('4.0')
  })

  it('レビューがなければ null', () => {
    expect(formatAverageRating(null)).toBeNull()
  })
})
