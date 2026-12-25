import type { TrialReview } from "@/lib/trial"
import { cn } from "@/lib/utils"

type TrialReviewSummaryProps = {
  review: TrialReview
  className?: string
}

const TrialReviewSummary = ({ review, className }: TrialReviewSummaryProps) => {
  const { myRating, otherReviewCount, weightedAverageRating } = review
  const total = otherReviewCount + (myRating === null ? 0 : 1)

  return (
    <p
      data-slot="trial-review-summary"
      className={cn("text-xs text-muted-foreground", className)}
    >
      {weightedAverageRating === null
        ? "-"
        : `★${(Math.round(weightedAverageRating * 10) / 10).toFixed(1)} (${total} 件)`}
    </p>
  )
}

export { TrialReviewSummary }
export type { TrialReviewSummaryProps }
