import { useState } from "react"

import { Button } from "@/components/ui/button"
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
  const canShare = typeof navigator.share === "function"

  const copy = async () => {
    try {
      await writeToClipboard(sharedTrialUrl(trialId))
      setFeedback({ kind: "copied", message: "共有リンクをコピーしました" })
    } catch {
      setFeedback({ kind: "failed", message: "コピーに失敗しました" })
    }
  }

  const share = async () => {
    try {
      await navigator.share({ url: sharedTrialUrl(trialId) })
      setFeedback(null)
    } catch (error) {
      // 利用者が共有シートを閉じたときは失敗として扱わない
      if (error instanceof DOMException && error.name === "AbortError") return
      setFeedback({ kind: "failed", message: "共有に失敗しました" })
    }
  }

  return (
    <section data-slot="share-link" className="flex flex-col gap-2">
      <h2 className="text-sm font-medium">共有リンク</h2>
      <p className="text-xs text-muted-foreground">リンクを開いた人は、ログインしなくても星をつけられます</p>
      <div className="flex flex-wrap gap-2">
        <Button variant="outline" size="sm" onClick={copy}>
          共有リンクをコピー
        </Button>
        {canShare && (
          <Button variant="outline" size="sm" onClick={share}>
            共有する
          </Button>
        )}
      </div>
      {feedback && (
        <p
          role={feedback.kind === "failed" ? "alert" : "status"}
          className={feedback.kind === "failed" ? "text-sm text-destructive" : "text-sm text-muted-foreground"}
        >
          {feedback.message}
        </p>
      )}
    </section>
  )
}

export { ShareLinkButton }
