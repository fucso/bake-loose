import { Pencil, Plus, Trash2 } from "lucide-react"
import { useState } from "react"
import { useMutation } from "urql"

import { ParameterItem } from "@/components/trials/ParameterItem"
import { ParameterFormModal } from "@/components/trials/ParameterFormModal"
import { Button } from "@/components/ui/button"
import { toUserFacingErrorMessage } from "@/lib/graphql-error"
import { isEditableParameter } from "@/lib/parameter-content"
import { formatParameter } from "@/lib/parameter-format"
import type { Parameter, Step } from "@/lib/trial"
import { useReportBusy } from "@/lib/use-report-busy"

type RemoveParameterData = {
  removeParameter: {
    id: string
  }
}

type RemoveParameterVariables = {
  trialId: string
  stepId: string
  parameterId: string
}

const REMOVE_PARAMETER_MUTATION = `
  mutation RemoveParameter($trialId: ID!, $stepId: ID!, $parameterId: ID!) {
    removeParameter(trialId: $trialId, stepId: $stepId, parameterId: $parameterId) {
      id
    }
  }
`

type ModalTarget = { mode: "add" } | { mode: "edit"; parameter: Parameter }

const parameterName = (parameter: Parameter): string => {
  const { label, value } = formatParameter(parameter)
  return label ?? value
}

type StepParameterListProps = {
  trialId: string
  step: Step
  /** バックエンドは完了済みの Trial・工程への操作を拒否するため、記録できない場合は操作 UI を出さない */
  editable: boolean
  disabled?: boolean
  onChanged: () => void
  onBusyChange?: (busy: boolean) => void
}

const StepParameterList = ({
  trialId,
  step,
  editable,
  disabled = false,
  onChanged,
  onBusyChange,
}: StepParameterListProps) => {
  const [modalTarget, setModalTarget] = useState<ModalTarget | null>(null)
  const [confirmingId, setConfirmingId] = useState<string | null>(null)
  const [failedRemoveId, setFailedRemoveId] = useState<string | null>(null)

  const [{ fetching: removing, error: removeError }, removeParameter] = useMutation<
    RemoveParameterData,
    RemoveParameterVariables
  >(REMOVE_PARAMETER_MUTATION)
  useReportBusy(removing, onBusyChange)
  const isDisabled = removing || disabled

  const handleRemove = async (parameterId: string) => {
    const result = await removeParameter({ trialId, stepId: step.id, parameterId })
    if (result.error) {
      setFailedRemoveId(parameterId)
    } else {
      setConfirmingId(null)
      onChanged()
    }
  }

  const startConfirming = (parameterId: string) => {
    setFailedRemoveId(null)
    setConfirmingId(parameterId)
  }

  const removeErrorMessage = toUserFacingErrorMessage(
    removeError,
    "パラメーターの削除に失敗しました"
  )

  const renderActions = (parameter: Parameter) => {
    if (!editable) {
      return undefined
    }

    const name = parameterName(parameter)

    if (confirmingId === parameter.id) {
      return (
        <span className="flex shrink-0 items-center gap-1">
          <span className="text-xs text-muted-foreground">削除しますか？</span>
          <Button
            type="button"
            size="xs"
            variant="destructive"
            disabled={isDisabled}
            onClick={() => handleRemove(parameter.id)}
          >
            削除
          </Button>
          <Button
            type="button"
            size="xs"
            variant="ghost"
            disabled={isDisabled}
            onClick={() => setConfirmingId(null)}
          >
            やめる
          </Button>
        </span>
      )
    }

    return (
      <span className="flex shrink-0 items-center gap-1">
        {/* 未知の種別は入力フォームに写せないため編集させない（削除は種別によらず行える） */}
        {isEditableParameter(parameter) && (
          <Button
            type="button"
            size="icon-xs"
            variant="ghost"
            aria-label={`${name} を編集`}
            disabled={isDisabled}
            onClick={() => setModalTarget({ mode: "edit", parameter })}
          >
            <Pencil aria-hidden="true" />
          </Button>
        )}
        <Button
          type="button"
          size="icon-xs"
          variant="ghost"
          aria-label={`${name} を削除`}
          disabled={isDisabled}
          onClick={() => startConfirming(parameter.id)}
        >
          <Trash2 aria-hidden="true" />
        </Button>
      </span>
    )
  }

  return (
    <div className="flex flex-col gap-2">
      {step.parameters.length === 0 ? (
        <p className="text-sm text-muted-foreground">パラメーターは記録されていません</p>
      ) : (
        <ul>
          {step.parameters.map((parameter) => (
            <ParameterItem
              key={parameter.id}
              parameter={parameter}
              actions={renderActions(parameter)}
            />
          ))}
        </ul>
      )}

      {/* 失敗した行の確認中だけ出す。確認をやめた後や別の行の確認には持ち越さない */}
      {confirmingId !== null && confirmingId === failedRemoveId && removeErrorMessage && (
        <p className="text-sm text-destructive">{removeErrorMessage}</p>
      )}

      {editable && (
        <div>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={isDisabled}
            onClick={() => setModalTarget({ mode: "add" })}
          >
            <Plus aria-hidden="true" data-icon="inline-start" />
            パラメーター追加
          </Button>
        </div>
      )}

      {/*
        モーダルは初期値を生成時に確定させるため、開いている間だけマウントする。
        閉じずに対象が切り替わっても前のパラメーターの入力内容が残らないよう、key で作り直す。
      */}
      {modalTarget && (
        <ParameterFormModal
          key={modalTarget.mode === "edit" ? modalTarget.parameter.id : "add"}
          open
          onOpenChange={(open) => {
            if (!open) {
              setModalTarget(null)
            }
          }}
          trialId={trialId}
          stepId={step.id}
          parameter={modalTarget.mode === "edit" ? modalTarget.parameter : undefined}
          onSaved={onChanged}
          onBusyChange={onBusyChange}
        />
      )}
    </div>
  )
}

export { StepParameterList }
export type { StepParameterListProps }
