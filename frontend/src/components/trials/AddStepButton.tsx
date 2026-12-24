import { useState } from "react"
import { useMutation } from "urql"

import { StepFormModal, type StepFormValues } from "@/components/trials/StepFormModal"
import { Button } from "@/components/ui/button"
import { toUserFacingErrorMessage } from "@/lib/graphql-error"
import { useReportBusy } from "@/lib/use-report-busy"
import { useSingleFlight } from "@/lib/use-single-flight"

type AddStepData = {
  addStep: {
    id: string
    name: string
    position: number
    startedAt: string | null
  }
}

type AddStepVariables = {
  trialId: string
  input: {
    name: string
    startedAt: string | null
  }
}

// position は追加時に既存の工程数から自動採番されるため、入力には含めない
const ADD_STEP_MUTATION = `
  mutation AddStep($trialId: ID!, $input: AddStepInput!) {
    addStep(trialId: $trialId, input: $input) {
      id
      name
      position
      startedAt
    }
  }
`

type AddStepButtonProps = {
  trialId: string
  onAdded: () => void
  onBusyChange?: (busy: boolean) => void
  /** 工程が 0 件の空状態では、次の操作として目立たせるため default（黒塗り）にする */
  variant?: "default" | "outline"
}

const AddStepButton = ({ trialId, onAdded, onBusyChange, variant = "outline" }: AddStepButtonProps) => {
  const [isOpen, setIsOpen] = useState(false)
  // mutation の error は次の実行まで残るため、開き直したときに前回の失敗を持ち越さないよう自前で保持する
  const [errorMessage, setErrorMessage] = useState<string | null>(null)
  const [{ fetching }, addStep] = useMutation<AddStepData, AddStepVariables>(ADD_STEP_MUTATION)
  const singleFlight = useSingleFlight()
  useReportBusy(fetching, onBusyChange)

  const handleOpenChange = (nextOpen: boolean) => {
    if (nextOpen) {
      setErrorMessage(null)
    }
    setIsOpen(nextOpen)
  }

  const handleSubmit = ({ name, startedAt }: StepFormValues) =>
    singleFlight(async () => {
      const result = await addStep({ trialId, input: { name, startedAt } })
      if (result.error) {
        setErrorMessage(toUserFacingErrorMessage(result.error, "工程の追加に失敗しました"))
        return
      }

      setIsOpen(false)
      onAdded()
    })

  return (
    <>
      <Button
        variant={variant}
        size={variant === "outline" ? "sm" : "default"}
        onClick={() => handleOpenChange(true)}
      >
        + 工程を追加
      </Button>

      <StepFormModal
        open={isOpen}
        onOpenChange={handleOpenChange}
        title="工程を追加"
        submitLabel="追加"
        initialName=""
        initialStartedAt={null}
        submitting={fetching}
        errorMessage={errorMessage}
        onSubmit={handleSubmit}
      />
    </>
  )
}

export { AddStepButton }
export type { AddStepButtonProps }
