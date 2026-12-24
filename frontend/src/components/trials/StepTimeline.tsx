import { useEffect, useRef } from "react"

import { AddStepButton } from "@/components/trials/AddStepButton"
import { StepCard } from "@/components/trials/StepCard"
import { EmptyState } from "@/components/ui-states/EmptyState"
import type { Step, TrialStatus } from "@/lib/trial"

type StepTimelineProps = {
  trialId: string
  steps: Step[]
  trialStatus: TrialStatus
  onChanged: () => void
  /** 完了処理中・反映待ちは、完了していく Trial へ記録操作が並走しないよう操作を出さない */
  completionPending?: boolean
  onBusyChange?: (busy: boolean) => void
}

const findCurrentStepId = (sortedSteps: Step[], trialStatus: TrialStatus): string | null => {
  if (trialStatus === "COMPLETED") {
    return null
  }
  return sortedSteps.find((step) => !step.isCompleted)?.id ?? null
}

const StepTimeline = ({
  trialId,
  steps,
  trialStatus,
  onChanged,
  completionPending = false,
  onBusyChange,
}: StepTimelineProps) => {
  const sortedSteps = [...steps].sort((a, b) => a.position - b.position)
  const currentStepId = findCurrentStepId(sortedSteps, trialStatus)
  const currentStepRef = useRef<HTMLLIElement>(null)
  const canRecord = trialStatus === "IN_PROGRESS" && !completionPending

  useEffect(() => {
    // jsdom など scrollIntoView を実装しない環境があるため存在確認してから呼ぶ
    // 既に視界にある場合は動かさないよう nearest を使い、不要なスクロールを避ける
    currentStepRef.current?.scrollIntoView?.({ block: "nearest" })
  }, [currentStepId])

  return (
    <div className="flex flex-col gap-3">
      {sortedSteps.length === 0 ? (
        <EmptyState
          message="まだ工程が記録されていません"
          action={
            canRecord && (
              <AddStepButton
                trialId={trialId}
                onAdded={onChanged}
                onBusyChange={onBusyChange}
                variant="default"
              />
            )
          }
        />
      ) : (
        <ol data-slot="step-timeline" className="flex flex-col gap-3">
          {sortedSteps.map((step) => {
            const isCurrent = step.id === currentStepId
            return (
              <li
                key={step.id}
                ref={isCurrent ? currentStepRef : undefined}
                aria-current={isCurrent ? "step" : undefined}
              >
                <StepCard
                  trialId={trialId}
                  step={step}
                  isCurrent={isCurrent}
                  defaultExpanded={trialStatus === "IN_PROGRESS" && !step.isCompleted}
                  canRecord={canRecord && !step.isCompleted}
                  onChanged={onChanged}
                  onBusyChange={onBusyChange}
                />
              </li>
            )
          })}
        </ol>
      )}

      {canRecord && sortedSteps.length > 0 && (
        <div>
          <AddStepButton trialId={trialId} onAdded={onChanged} onBusyChange={onBusyChange} />
        </div>
      )}
    </div>
  )
}

export { StepTimeline }
export type { StepTimelineProps }
