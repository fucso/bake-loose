import { useState } from "react"

import { sharedTrialUrl } from "@/lib/shared-trial"

type ShareLinkButtonProps = {
  trialId: string
}

// navigator.clipboard は HTTPS と localhost 以外（LAN の IP で開いた dev サーバーなど）では未定義
const writeToClipboard = async (text: string): Promise<void> => {
  if (navigator.clipboard) {
    await navigator.clipboard.writeText(text)
    return
  }
  const field = document.createElement("textarea")
  field.value = text
  field.setAttribute("readonly", "")
  field.style.position = "fixed"
  field.style.opacity = "0"
  document.body.appendChild(field)
  try {
    field.focus()
    field.select()
    if (!document.execCommand("copy")) throw new Error("copy command was rejected")
  } finally {
    field.remove()
  }
}

type Feedback = { kind: "copied" | "failed"; message: string }

const ShareLinkButton = ({ trialId }: ShareLinkButtonProps) => {
  const [feedback, setFeedback] = useState<Feedback | null>(null)

  const copy = async () => {
    try {
      await writeToClipboard(sharedTrialUrl(trialId))
      setFeedback({ kind: "copied", message: "コピーしました" })
    } catch {
      setFeedback({ kind: "failed", message: "コピーに失敗しました" })
    }
  }

  return (
    <>
      {/* 見た目は状態のチップと同じ大きさにし、押せる範囲だけを ::after で広げる */}
      <button
        type="button"
        data-slot="share-link"
        onClick={copy}
        className="relative inline-flex shrink-0 items-center rounded-full bg-primary/10 px-2 py-0.5 text-xs font-medium text-primary transition-colors outline-none after:absolute after:-inset-x-1 after:-inset-y-3 hover:bg-primary/20 focus-visible:ring-3 focus-visible:ring-ring/50"
      >
        公開リンクをコピー
      </button>
      {feedback && (
        <span
          role={feedback.kind === "failed" ? "alert" : "status"}
          className={feedback.kind === "failed" ? "text-xs text-destructive" : "text-xs text-muted-foreground"}
        >
          {feedback.message}
        </span>
      )}
    </>
  )
}

export { ShareLinkButton }
