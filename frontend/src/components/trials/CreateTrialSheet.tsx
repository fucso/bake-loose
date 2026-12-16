import { useState, type FormEvent } from "react"
import { useMutation } from "urql"

import { Button, buttonVariants } from "@/components/ui/button"
import { Dialog, DialogClose, DialogSheetPopup, DialogTitle } from "@/components/ui/dialog"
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

/** 試行名の最大文字数（backend の trial_name_validator と同じ上限） */
const MAX_TRIAL_NAME_LENGTH = 100

/** 作成の失敗理由が GraphQL エラーとして得られなかった場合に表示する汎用メッセージ */
const FALLBACK_ERROR_MESSAGE = "試行の作成に失敗しました"

type CreateTrialSheetProps = {
  /** 作成する Trial が属するプロジェクトID */
  projectId: string
  /** シートの開閉状態 */
  open: boolean
  /** 開閉状態が変化したときのハンドラ（キャンセル・背景クリック・Escキー押下時にも呼ばれる。作成中は閉じる操作では呼ばれない） */
  onOpenChange: (open: boolean) => void
  /** Trial の作成に成功したときのハンドラ */
  onCreated: () => void
}

/**
 * Trial を新規作成するボトムシート。
 *
 * name・memo はいずれも任意入力のため、未入力のままでも作成できる。
 * 未入力の項目は空文字ではなく null を送り、バックエンド上も「未設定」として扱わせる。
 */
const CreateTrialSheet = ({
  projectId,
  open,
  onOpenChange,
  onCreated,
}: CreateTrialSheetProps) => {
  const [name, setName] = useState("")
  const [memo, setMemo] = useState("")
  // useMutation が保持する error はシートを閉じてもクリアされず、再度開いたときに
  // 前回の失敗メッセージが残ってしまうため、表示用のエラーは自前の state で管理する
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
      {/* 調理中の片手操作を想定し、親指の届く画面下端から開くシートにする */}
      <DialogSheetPopup>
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
      </DialogSheetPopup>
    </Dialog>
  )
}

export { CreateTrialSheet }
export type { CreateTrialSheetProps }
