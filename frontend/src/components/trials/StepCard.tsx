import { ChevronDown } from "lucide-react"
import { useCallback, useState } from "react"

import { ImageGallery } from "@/components/images/ImageGallery"
import { StepActions } from "@/components/trials/StepActions"
import { StepParameterList } from "@/components/trials/StepParameterList"
import { formatDateTime } from "@/lib/datetime"
import type { Step } from "@/lib/trial"
import { cn } from "@/lib/utils"

type StepCardProps = {
  trialId: string
  step: Step
  isCurrent: boolean
  /** 初期表示のみに使う。以降の開閉はユーザー操作を優先し、この値の変化では同期しない */
  defaultExpanded: boolean
  canRecord: boolean
  onChanged: () => void
  onBusyChange?: (busy: boolean) => void
}

/** Trial のステータス（記録中 / 完了）と区別できるよう、工程側は別の語を使う */
const stepStateLabel = (step: Step, isCurrent: boolean): string => {
  if (step.isCompleted) {
    return "完了"
  }
  return isCurrent ? "進行中" : "未着手"
}

const StepCard = ({
  trialId,
  step,
  isCurrent,
  defaultExpanded,
  canRecord,
  onChanged,
  onBusyChange,
}: StepCardProps) => {
  const [isExpanded, setIsExpanded] = useState(defaultExpanded)
  const contentId = `step-parameters-${step.id}`

  // 工程の操作とパラメーターの操作は同じ工程を更新し、並走すると不整合を招くため、
  // どれかの送信中は他の記録操作を止める。Trial の完了操作を止めるため親にも伝える
  const [busyOperations, setBusyOperations] = useState(0)
  const handleBusyChange = useCallback(
    (busy: boolean) => {
      setBusyOperations((count) => count + (busy ? 1 : -1))
      onBusyChange?.(busy)
    },
    [onBusyChange]
  )
  const busy = busyOperations > 0

  return (
    <div
      data-slot="step-card"
      className={cn(
        "rounded-lg border bg-card text-card-foreground",
        isCurrent ? "border-primary" : "border-border"
      )}
    >
      <button
        type="button"
        onClick={() => setIsExpanded((expanded) => !expanded)}
        aria-expanded={isExpanded}
        aria-controls={contentId}
        className="flex w-full items-start gap-3 p-4 text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
      >
        <span className="mt-0.5 flex size-6 shrink-0 items-center justify-center rounded-full bg-muted text-xs font-medium text-muted-foreground">
          {step.position + 1}
        </span>

        <span className="flex min-w-0 flex-1 flex-col gap-1">
          <span className="flex flex-wrap items-center gap-2">
            <span className="font-medium break-words">{step.name}</span>
            <span className="text-xs text-muted-foreground">
              {stepStateLabel(step, isCurrent)}
            </span>
          </span>

          <span className="text-xs text-muted-foreground">
            パラメーター {step.parameters.length}件
            {step.startedAt && ` ・ 開始 ${formatDateTime(step.startedAt)}`}
            {step.completedAt && ` ・ 完了 ${formatDateTime(step.completedAt)}`}
          </span>
        </span>

        <ChevronDown
          aria-hidden="true"
          className={cn(
            "mt-0.5 size-4 shrink-0 text-muted-foreground transition-transform",
            isExpanded && "rotate-180"
          )}
        />
      </button>

      <div id={contentId} hidden={!isExpanded} className="border-t border-border px-4 py-3 pl-13">
        <StepParameterList
          trialId={trialId}
          step={step}
          editable={canRecord}
          disabled={busy}
          onChanged={onChanged}
          onBusyChange={handleBusyChange}
        />

        {/* 画像は完了後も追加・削除できるため、canRecord で出し分けない */}
        <div className="mt-3">
          <ImageGallery
            target={{ kind: "step", trialId, stepId: step.id }}
            images={step.images}
            onChanged={onChanged}
            onUrlExpired={onChanged}
          />
        </div>

        {canRecord && (
          <div className="mt-3">
            <StepActions
              trialId={trialId}
              step={step}
              disabled={busy}
              onChanged={onChanged}
              onBusyChange={handleBusyChange}
            />
          </div>
        )}
      </div>
    </div>
  )
}

export { StepCard }
export type { StepCardProps }
