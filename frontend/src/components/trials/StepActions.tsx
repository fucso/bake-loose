import { useState } from "react"
import { useMutation } from "urql"

import { StepFormModal, type StepFormValues } from "@/components/trials/StepFormModal"
import { Button } from "@/components/ui/button"
import { toUserFacingErrorMessage } from "@/lib/graphql-error"
import { fromDateTimeLocalValue, toDateTimeLocalValue } from "@/lib/datetime"
import type { Step } from "@/lib/trial"
import { useReportBusy } from "@/lib/use-report-busy"
import { useSingleFlight } from "@/lib/use-single-flight"

type UpdateStepData = {
  updateStep: {
    id: string
    name: string
    startedAt: string | null
  }
}

type UpdateStepVariables = {
  trialId: string
  stepId: string
  input: {
    name: string
    // 省略するとバックエンドの値を変更しない。null は未設定に戻す
    startedAt?: string | null
  }
}

const UPDATE_STEP_MUTATION = `
  mutation UpdateStep($trialId: ID!, $stepId: ID!, $input: UpdateStepInput!) {
    updateStep(trialId: $trialId, stepId: $stepId, input: $input) {
      id
      name
      startedAt
    }
  }
`

type CompleteStepData = {
  completeStep: {
    id: string
    isCompleted: boolean
    completedAt: string | null
  }
}

type CompleteStepVariables = {
  trialId: string
  stepId: string
}

// completedAt を省略するとバックエンドが現在時刻を設定する
const COMPLETE_STEP_MUTATION = `
  mutation CompleteStep($trialId: ID!, $stepId: ID!) {
    completeStep(trialId: $trialId, stepId: $stepId) {
      id
      isCompleted
      completedAt
    }
  }
`

type StepActionsProps = {
  /** 工程が属する Trial の ID */
  trialId: string
  /** 操作対象の工程 */
  step: Step
  /** 操作を無効にする（同じ工程のパラメーター操作の送信中など、並走させたくない場合） */
  disabled?: boolean
  /** 工程の更新・完了に成功したときのハンドラ */
  onChanged: () => void
  /** 更新・完了の送信中かどうかが変化したときのハンドラ */
  onBusyChange?: (busy: boolean) => void
}

/**
 * 工程1件に対する記録操作（編集・完了）。
 *
 * 記録中はカードを開いたまま操作できるよう、工程カードの本文内に配置する。
 * 完了済みの工程・完了済み Trial では操作できないため、表示するかどうかは呼び出し元が判断する。
 */
const StepActions = ({
  trialId,
  step,
  disabled = false,
  onChanged,
  onBusyChange,
}: StepActionsProps) => {
  const [isEditing, setIsEditing] = useState(false)
  // ミューテーションの error は次の実行までクリアされないため、表示用のメッセージは
  // 自前で保持し、次の操作を始めた時点で破棄する
  const [updateErrorMessage, setUpdateErrorMessage] = useState<string | null>(null)
  const [completeErrorMessage, setCompleteErrorMessage] = useState<string | null>(null)

  const [{ fetching: updating }, updateStep] = useMutation<UpdateStepData, UpdateStepVariables>(
    UPDATE_STEP_MUTATION
  )
  const [{ fetching: completing }, completeStep] = useMutation<
    CompleteStepData,
    CompleteStepVariables
  >(COMPLETE_STEP_MUTATION)

  // 片方の送信中にもう片方を実行すると2つの更新が並走し、どちらの結果が
  // 最後に反映されるかが不定になるため、どちらか実行中は両方を止める
  const isSubmitting = updating || completing
  // 完了に成功してから再取得で工程が完了済みになるまでの間、完了済みの工程への操作を無効にする。
  // 再取得が遅い・失敗した場合に、成功済みの完了をもう一度押して「既に完了」エラーになるのを防ぐ
  const [completeRequested, setCompleteRequested] = useState(false)
  const isDisabled = isSubmitting || completeRequested || disabled
  // 更新と完了は同時に走らせない。同一 tick の連続実行は disabled より先に ref で弾く
  const singleFlight = useSingleFlight()
  useReportBusy(isSubmitting, onBusyChange)

  const handleOpenChange = (nextOpen: boolean) => {
    if (nextOpen) {
      setUpdateErrorMessage(null)
    }
    setIsEditing(nextOpen)
  }

  const handleSubmit = ({ name, startedAt }: StepFormValues) =>
    singleFlight(async () => {
      // startedAt の空欄は「未設定に戻す」意図として null を送り、バックエンド側の値をクリアする。
      // 入力欄は分単位のため、分まで同じ値は変更なしとみなして送らない。
      // 送ると秒以下を持つ既存の開始日時が、名前だけの編集で :00 秒に丸められてしまう。
      const isStartedAtUnchanged =
        startedAt === fromDateTimeLocalValue(toDateTimeLocalValue(step.startedAt))
      const result = await updateStep({
        trialId,
        stepId: step.id,
        input: isStartedAtUnchanged ? { name } : { name, startedAt },
      })
      if (result.error) {
        setUpdateErrorMessage(toUserFacingErrorMessage(result.error, "工程の更新に失敗しました"))
        return
      }

      setIsEditing(false)
      setCompleteErrorMessage(null)
      onChanged()
    })

  const handleComplete = () =>
    singleFlight(async () => {
      setCompleteErrorMessage(null)

      const result = await completeStep({ trialId, stepId: step.id })
      if (result.error) {
        setCompleteErrorMessage(toUserFacingErrorMessage(result.error, "工程の完了に失敗しました"))
        return
      }

      setCompleteRequested(true)
      onChanged()
    })

  return (
    <div data-slot="step-actions" className="flex flex-col gap-2">
      {completeErrorMessage && (
        <p role="alert" className="text-sm text-destructive">
          {completeErrorMessage}
        </p>
      )}

      <div className="flex flex-wrap gap-2">
        <Button
          variant="outline"
          size="sm"
          disabled={isDisabled}
          onClick={() => handleOpenChange(true)}
        >
          工程を編集
        </Button>
        <Button size="sm" disabled={isDisabled} onClick={handleComplete}>
          工程を完了にする
        </Button>
      </div>

      <StepFormModal
        open={isEditing}
        onOpenChange={handleOpenChange}
        title="工程を編集"
        submitLabel="保存"
        initialName={step.name}
        initialStartedAt={step.startedAt}
        submitting={updating}
        errorMessage={updateErrorMessage}
        onSubmit={handleSubmit}
      />
    </div>
  )
}

export { StepActions }
export type { StepActionsProps }
