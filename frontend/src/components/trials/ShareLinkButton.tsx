import { useState } from "react"

import { Button } from "@/components/ui/button"
import { sharedTrialUrl } from "@/lib/shared-trial"

type ShareLinkButtonProps = {
  trialId: string
}

type Feedback = { kind: "copied" | "failed"; message: string }

const ShareLinkButton = ({ trialId }: ShareLinkButtonProps) => {
  const [feedback, setFeedback] = useState<Feedback | null>(null)
  const canShare = typeof navigator.share === "function"

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(sharedTrialUrl(trialId))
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
