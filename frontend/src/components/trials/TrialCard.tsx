import { Link } from "react-router-dom"

import { TrialReviewSummary } from "@/components/trials/TrialReviewSummary"
import { TrialStatusBadge } from "@/components/trials/TrialStatusBadge"
import { formatDateTime } from "@/lib/datetime"
import { FALLBACK_TRIAL_NAME, type TrialReview, type TrialStatus } from "@/lib/trial"
import { cn } from "@/lib/utils"

type Trial = {
  id: string
  name: string | null
  status: TrialStatus
  completedAt: string | null
} & Partial<TrialReview>

type TrialCardProps = {
  trial: Trial
  projectId: string
  className?: string
}

const TrialCard = ({ trial, projectId, className }: TrialCardProps) => {
  return (
    <Link
      to={`/projects/${projectId}/trials/${trial.id}`}
      data-slot="trial-card"
      className={cn(
        "flex flex-col gap-2 rounded-lg border border-border bg-card p-4 text-card-foreground transition-colors hover:bg-muted",
        className
      )}
    >
      <div className="flex items-start justify-between gap-2">
        <span className={cn("font-medium", !trial.name && "text-muted-foreground")}>
          {trial.name || FALLBACK_TRIAL_NAME}
        </span>
        <TrialStatusBadge status={trial.status} />
      </div>
      {trial.completedAt && (
        <span className="text-xs text-muted-foreground">完了 {formatDateTime(trial.completedAt)}</span>
      )}
      {trial.status === "COMPLETED" && (
        <TrialReviewSummary
          review={{
            myRating: trial.myRating ?? null,
            otherReviewCount: trial.otherReviewCount ?? 0,
            weightedAverageRating: trial.weightedAverageRating ?? null,
          }}
        />
      )}
    </Link>
  )
}

export { TrialCard }
export type { Trial, TrialCardProps }
