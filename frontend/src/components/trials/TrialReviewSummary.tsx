import { formatAverageRating } from "@/lib/trial-review"
import type { TrialReview } from "@/lib/trial"
import { cn } from "@/lib/utils"

type TrialReviewSummaryProps = {
  review: TrialReview
  className?: string
}

/** 完成した Trial のレビュー集計。未レビューと星0は文言で区別する */
const TrialReviewSummary = ({ review, className }: TrialReviewSummaryProps) => {
  const average = formatAverageRating(review.weightedAverageRating)
  const mine = review.myRating === null ? "自分 未レビュー" : `自分 ★${review.myRating}`

  return (
    <p
      data-slot="trial-review-summary"
      className={cn("text-xs text-muted-foreground", className)}
    >
      {average === null ? "レビューなし" : `★${average}`}
      {" ・ "}
      {mine}
      {" ・ "}
      {`他の人 ${review.otherReviewCount}件`}
    </p>
  )
}

export { TrialReviewSummary }
export type { TrialReviewSummaryProps }
