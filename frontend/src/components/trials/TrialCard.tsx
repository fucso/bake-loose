import { Link } from "react-router-dom"

import { TrialStatusBadge } from "@/components/trials/TrialStatusBadge"
import { formatDateTime } from "@/lib/datetime"
import { FALLBACK_TRIAL_NAME, type TrialStatus } from "@/lib/trial"
import { cn } from "@/lib/utils"

/** Trial 一覧カードの表示に必要な最小限のフィールド */
type Trial = {
  id: string
  name: string | null
  status: TrialStatus
  completedAt: string | null
}

type TrialCardProps = {
  /** 表示する Trial */
  trial: Trial
  /** 詳細画面への遷移先 URL を組み立てるためのプロジェクトID */
  projectId: string
  className?: string
}

/**
 * Trial 1件をカードとして表示し、Trial 詳細画面へのリンクにする。
 *
 * 状態バッジと名称未設定時のラベルは Trial 詳細と共通のものを使い、
 * 一覧から詳細へ移っても同じ Trial の表示が変わらないようにする。
 */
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
    </Link>
  )
}

export { TrialCard }
export type { Trial, TrialCardProps }
