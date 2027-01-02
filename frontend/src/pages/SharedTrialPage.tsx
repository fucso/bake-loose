import { useState } from "react"
import { Link, useParams } from "react-router-dom"
import { useQuery } from "urql"

import { useAuth } from "@/auth/auth-context"
import { TrialRatingControl } from "@/components/trials/TrialRatingControl"
import { Button } from "@/components/ui/button"
import { ErrorState } from "@/components/ui-states/ErrorState"
import { LoadingSpinner } from "@/components/ui-states/LoadingSpinner"
import { formatDateTime } from "@/lib/datetime"
import { FALLBACK_TRIAL_NAME } from "@/lib/trial"
import { normalizeTrialId } from "@/lib/trial-id"

type SharedTrial = {
  id: string
  name: string | null
  completedAt: string | null
  myRating: number | null
  canReview: boolean
}

type SharedTrialData = { sharedTrial: SharedTrial }

const SHARED_TRIAL_QUERY = `
  query SharedTrial($id: ID!) {
    sharedTrial(id: $id) {
      id
      name
      completedAt
      myRating
      canReview
    }
  }
`

const NOT_FOUND_MESSAGE = "指定された試行が見つかりません"

const SharedTrialPage = () => {
  const { trialId } = useParams<{ trialId: string }>()
  const { loading: authLoading, uid, signIn } = useAuth()
  const normalizedTrialId = normalizeTrialId(trialId)
  const canQuery = !authLoading && normalizedTrialId !== null
  const [signInError, setSignInError] = useState<string | null>(null)
  const [{ data, error, fetching }, reexecute] = useQuery<SharedTrialData, { id: string }>({
    query: SHARED_TRIAL_QUERY,
    variables: { id: normalizedTrialId ?? "" },
    pause: !canQuery,
  })
  const [rated, setRated] = useState<{ source: SharedTrial; rating: number } | null>(null)

  const [loginRequiredFor, setLoginRequiredFor] = useState<SharedTrial | null>(null)

  const handleSignIn = async () => {
    setSignInError(null)
    try {
      await signIn()
    } catch {
      setSignInError("ログインに失敗しました")
    }
  }

  const notFound =
    normalizedTrialId === null || error?.graphQLErrors[0]?.extensions?.code === "NOT_FOUND"
  const trial = data?.sharedTrial

  let body
  if (notFound) {
    body = <ErrorState message={NOT_FOUND_MESSAGE} />
  } else if (error) {
    body = (
      <ErrorState
        message="試行の取得に失敗しました"
        onRetry={() => reexecute({ requestPolicy: "network-only" })}
      />
    )
  } else if (authLoading || fetching || !trial) {
    body = <LoadingSpinner message="読み込み中..." />
  } else {
    const myRating = rated?.source === trial ? rated.rating : trial.myRating
    const canReview = trial.canReview && loginRequiredFor !== trial
    body = (
      <div className="flex flex-col gap-6">
        <div className="flex flex-col gap-2">
          <h1 className="text-2xl font-bold break-words">{trial.name ?? FALLBACK_TRIAL_NAME}</h1>
          {trial.completedAt && (
            <p className="text-sm text-muted-foreground">完了日時: {formatDateTime(trial.completedAt)}</p>
          )}
        </div>

        {canReview ? (
          <TrialRatingControl
            trialId={trial.id}
            rating={myRating}
            shared
            onRejected={(rejected) => {
              if (rejected.graphQLErrors[0]?.extensions?.code !== "REVIEWED_LOGIN_REQUIRED") return
              setLoginRequiredFor(trial)
              reexecute({ requestPolicy: "network-only" })
            }}
            onRated={({ myRating: next }) => next !== null && setRated({ source: trial, rating: next })}
          />
        ) : (
          <div className="flex flex-col gap-2">
            {/* 送信が拒否された直後の myRating は拒否前に取得した値なので、再取得が返るまで出さない */}
            {!trial.canReview && trial.myRating !== null && (
              <p role="img" aria-label={`このブラウザでつけた星: ${trial.myRating}`} className="text-3xl">
                <span className="text-primary">{"★".repeat(trial.myRating)}</span>
                <span className="text-muted-foreground">{"☆".repeat(5 - trial.myRating)}</span>
              </p>
            )}
            <p role="status" className="text-sm">
              このブラウザからはレビュー済みです。変更するにはログインしてください
            </p>
          </div>
        )}

        {!uid && (
          <div className="flex flex-col items-start gap-2">
            <Button variant={canReview ? "outline" : "default"} size="sm" onClick={handleSignIn}>
              Google でログイン
            </Button>
            {signInError && (
              <p role="alert" className="text-sm text-destructive">
                {signInError}
              </p>
            )}
          </div>
        )}
      </div>
    )
  }

  return (
    <div className="font-sans">
      <header className="flex items-center justify-between border-b px-8 py-4">
        <span className="text-xl font-bold">bake-loose</span>
        {uid && (
          <Link to="/projects" className="text-sm text-muted-foreground transition-colors hover:text-foreground">
            プロジェクト一覧へ
          </Link>
        )}
      </header>
      <main className="p-8">{body}</main>
    </div>
  )
}

export default SharedTrialPage
