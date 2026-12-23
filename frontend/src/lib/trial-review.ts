import type { TrialReview } from "@/lib/trial"

/** 加重平均を小数第1位に四捨五入した表示。レビューが1件もなければ null */
const formatAverageRating = (average: number | null): string | null =>
  average === null ? null : average.toFixed(1)

const hasAnyReview = (review: TrialReview): boolean =>
  review.myRating !== null || review.otherReviewCount > 0

export { formatAverageRating, hasAnyReview }
