import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'

import { TrialReviewSummary } from './TrialReviewSummary'

const text = () => screen.getByText(/他の人/).textContent

describe('TrialReviewSummary', () => {
  it('自分と他の人のレビューがある: 平均を小数第1位に丸めて表示する', () => {
    render(
      <TrialReviewSummary
        review={{ myRating: 5, otherReviewCount: 4, weightedAverageRating: 3.6666 }}
      />,
    )
    expect(text()).toBe('★3.7 ・ 自分 ★5 ・ 他の人 4件')
  })

  it('自分が星0: 未レビューではなく「自分 ★0」と表示する', () => {
    render(
      <TrialReviewSummary
        review={{ myRating: 0, otherReviewCount: 0, weightedAverageRating: 0 }}
      />,
    )
    expect(text()).toBe('★0.0 ・ 自分 ★0 ・ 他の人 0件')
  })

  it('他の人のレビューだけ: 自分は未レビューと表示する', () => {
    render(
      <TrialReviewSummary
        review={{ myRating: null, otherReviewCount: 2, weightedAverageRating: 4 }}
      />,
    )
    expect(text()).toBe('★4.0 ・ 自分 未レビュー ・ 他の人 2件')
  })

  it('レビューが1件もない: 平均を出さず、星0と区別する', () => {
    render(
      <TrialReviewSummary
        review={{ myRating: null, otherReviewCount: 0, weightedAverageRating: null }}
      />,
    )
    expect(text()).toBe('レビューなし ・ 自分 未レビュー ・ 他の人 0件')
  })
})
