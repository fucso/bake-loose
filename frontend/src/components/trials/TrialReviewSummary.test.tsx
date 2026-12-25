import { render } from '@testing-library/react'
import { describe, expect, it } from 'vitest'

import type { TrialReview } from '@/lib/trial'
import { TrialReviewSummary } from './TrialReviewSummary'

const textOf = (review: TrialReview) =>
  render(<TrialReviewSummary review={review} />).container.textContent

const othersOnly = (weightedAverageRating: number): TrialReview => ({
  myRating: null,
  otherReviewCount: 2,
  weightedAverageRating,
})

describe('TrialReviewSummary', () => {
  it('自分のレビューも件数に含める', () => {
    expect(textOf({ myRating: 5, otherReviewCount: 4, weightedAverageRating: 4 })).toBe(
      '★4.0 (5 件)',
    )
  })

  it('自分がレビューしていなければ、他の人の件数だけを数える', () => {
    expect(textOf(othersOnly(4))).toBe('★4.0 (2 件)')
  })

  it('自分の星0も1件に数える', () => {
    expect(textOf({ myRating: 0, otherReviewCount: 0, weightedAverageRating: 0 })).toBe(
      '★0.0 (1 件)',
    )
  })

  it('レビューが1件もなければ「-」だけを表示する', () => {
    expect(textOf({ myRating: null, otherReviewCount: 0, weightedAverageRating: null })).toBe('-')
  })

  it.each([
    [3.6666, '3.7'],
    [3.64, '3.6'],
    // 二進数で .x5 に届かない値も、半分は切り上げる
    [1.45, '1.5'],
    [4.35, '4.4'],
    [4, '4.0'],
  ])('平均 %s は %s と表示する', (average, shown) => {
    expect(textOf(othersOnly(average))).toBe(`★${shown} (2 件)`)
  })
})
