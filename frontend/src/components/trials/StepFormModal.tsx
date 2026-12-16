import { useState, type FormEvent } from "react"

import { Button, buttonVariants } from "@/components/ui/button"
import { Dialog, DialogClose, DialogPopup, DialogTitle } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { fromDateTimeLocalValue, toDateTimeLocalValue } from "@/lib/datetime"
import { cn } from "@/lib/utils"

/** バックエンドの工程名の上限（step_name_validator.rs）。入力し切ってから送信で弾かれないよう入力段階で抑える */
const STEP_NAME_MAX_LENGTH = 100

type StepFormValues = {
  name: string
  startedAt: string | null
}

type StepFormModalProps = {
  open: boolean
  onOpenChange: (open: boolean) => void
  title: string
  submitLabel: string
  initialName: string
  initialStartedAt: string | null
  submitting: boolean
  errorMessage: string | null
  onSubmit: (values: StepFormValues) => void | Promise<void>
}

/** 追加・編集で共通の入力モーダル。ミューテーションの実行は呼び出し元に委ねる */
const StepFormModal = ({
  open,
  onOpenChange,
  title,
  submitLabel,
  initialName,
  initialStartedAt,
  submitting,
  errorMessage,
  onSubmit,
}: StepFormModalProps) => {
  const [name, setName] = useState(initialName)
  const [startedAt, setStartedAt] = useState(() => toDateTimeLocalValue(initialStartedAt))
  const [validationError, setValidationError] = useState<string | null>(null)

  // 開いた時点の最新値でフォームを初期化する（閉じている間の再取得を次回の表示に反映する）
  const [wasOpen, setWasOpen] = useState(open)
  if (open !== wasOpen) {
    setWasOpen(open)
    if (open) {
      setName(initialName)
      setStartedAt(toDateTimeLocalValue(initialStartedAt))
      setValidationError(null)
    }
  }

  const handleSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()

    const trimmedName = name.trim()
    if (trimmedName === "") {
      setValidationError("工程名を入力してください")
      return
    }
    setValidationError(null)

    onSubmit({ name: trimmedName, startedAt: fromDateTimeLocalValue(startedAt) })
  }

  // 入力の誤りは送信前に気づけるため、ミューテーションのエラーより優先して表示する
  const message = validationError ?? errorMessage

  // Dialog は発生源の詳細も渡すため、宣言した引数だけに絞って伝える。
  // 送信中の閉じる操作は無視する（閉じると失敗の表示先が無くなるため）。
  const handleOpenChange = (nextOpen: boolean) => {
    if (submitting && !nextOpen) {
      return
    }
    onOpenChange(nextOpen)
  }

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogPopup>
        <DialogTitle>{title}</DialogTitle>
        <form onSubmit={handleSubmit} className="mt-4 flex flex-col gap-3">
          <label className="flex flex-col gap-1 text-sm">
            <span>工程名</span>
            <Input
              autoFocus
              value={name}
              maxLength={STEP_NAME_MAX_LENGTH}
              onChange={(event) => setName(event.target.value)}
              disabled={submitting}
            />
          </label>

          <label className="flex flex-col gap-1 text-sm">
            <span>開始日時</span>
            <Input
              type="datetime-local"
              value={startedAt}
              onChange={(event) => setStartedAt(event.target.value)}
              disabled={submitting}
            />
          </label>
          {/* ラベルの読み上げに補足文が混ざらないよう、注記は label の外に置く */}
          <p className="-mt-2 text-xs text-muted-foreground">
            開始日時は任意項目です。空欄にすると未設定に戻ります。
          </p>

          {message && (
            <p role="alert" className="text-sm text-destructive">
              {message}
            </p>
          )}

          <div className="mt-2 flex justify-end gap-2">
            <DialogClose
              type="button"
              disabled={submitting}
              className={cn(buttonVariants({ variant: "outline" }))}
            >
              キャンセル
            </DialogClose>
            <Button type="submit" disabled={submitting}>
              {submitLabel}
            </Button>
          </div>
        </form>
      </DialogPopup>
    </Dialog>
  )
}

export { StepFormModal }
export type { StepFormModalProps, StepFormValues }
