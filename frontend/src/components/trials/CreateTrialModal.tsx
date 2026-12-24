import { useState, type FormEvent } from "react"
import { useMutation } from "urql"

import { Button, buttonVariants } from "@/components/ui/button"
import { Dialog, DialogClose, DialogPopup, DialogTitle } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { inputClassName } from "@/components/ui/input-class"
import { toUserFacingErrorMessage } from "@/lib/graphql-error"
import { cn } from "@/lib/utils"

type CreateTrialData = {
  createTrial: {
    id: string
  }
}

type CreateTrialVariables = {
  input: {
    projectId: string
    name: string | null
    memo: string | null
  }
}

// 作成結果は画面に直接反映せず、呼び出し元での一覧再取得に委ねるため id のみ取得する
const CREATE_TRIAL_MUTATION = `
  mutation CreateTrial($input: CreateTrialInput!) {
    createTrial(input: $input) {
      id
    }
  }
`

/** backend の trial_name_validator と同じ上限 */
const MAX_TRIAL_NAME_LENGTH = 100

const FALLBACK_ERROR_MESSAGE = "試行の作成に失敗しました"

type CreateTrialModalProps = {
  projectId: string
  open: boolean
  onOpenChange: (open: boolean) => void
  onCreated: () => void
}

const CreateTrialModal = ({
  projectId,
  open,
  onOpenChange,
  onCreated,
}: CreateTrialModalProps) => {
  const [name, setName] = useState("")
  const [memo, setMemo] = useState("")
  // useMutation の error は閉じても残り再表示されてしまうため、表示用のエラーは自前の state で管理する
  const [errorMessage, setErrorMessage] = useState<string | null>(null)
  const [{ fetching }, createTrial] = useMutation<CreateTrialData, CreateTrialVariables>(
    CREATE_TRIAL_MUTATION
  )

  const resetForm = () => {
    setName("")
    setMemo("")
    setErrorMessage(null)
  }

  const handleOpenChange = (nextOpen: boolean) => {
    // 作成中に閉じると失敗時のエラーを表示する先が無くなるため、Escキーや背景クリックでも閉じさせない
    if (!nextOpen && fetching) {
      return
    }
    if (!nextOpen) {
      resetForm()
    }
    onOpenChange(nextOpen)
  }

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()

    const trimmedName = name.trim()
    const trimmedMemo = memo.trim()

    const result = await createTrial({
      input: {
        projectId,
        name: trimmedName || null,
        memo: trimmedMemo || null,
      },
    })

    if (result.error) {
      setErrorMessage(toUserFacingErrorMessage(result.error, FALLBACK_ERROR_MESSAGE))
      return
    }

    resetForm()
    onCreated()
  }

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogPopup className="flex flex-col gap-4">
        <DialogTitle>新しい試行</DialogTitle>
        <form onSubmit={handleSubmit} className="flex flex-col gap-3">
          <label className="flex flex-col gap-1 text-sm">
            <span>試行名（任意）</span>
            <Input
              autoFocus
              value={name}
              maxLength={MAX_TRIAL_NAME_LENGTH}
              onChange={(event) => setName(event.target.value)}
              disabled={fetching}
            />
          </label>
          <label className="flex flex-col gap-1 text-sm">
            <span>メモ（任意）</span>
            <textarea
              rows={3}
              value={memo}
              onChange={(event) => setMemo(event.target.value)}
              disabled={fetching}
              className={cn(inputClassName, "resize-none")}
            />
          </label>
          {errorMessage && (
            <p role="alert" className="text-sm text-destructive">
              {errorMessage}
            </p>
          )}
          <div className="mt-2 flex justify-end gap-2">
            <DialogClose
              type="button"
              disabled={fetching}
              className={cn(buttonVariants({ variant: "outline" }))}
            >
              キャンセル
            </DialogClose>
            <Button type="submit" disabled={fetching}>
              作成
            </Button>
          </div>
        </form>
      </DialogPopup>
    </Dialog>
  )
}

export { CreateTrialModal }
export type { CreateTrialModalProps }
