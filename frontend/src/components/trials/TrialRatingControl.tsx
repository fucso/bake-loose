import { useState } from "react"
import { useMutation, type CombinedError } from "urql"

import { Button } from "@/components/ui/button"
import { toUserFacingErrorMessage } from "@/lib/graphql-error"
import type { TrialReview } from "@/lib/trial"
import { useSingleFlight } from "@/lib/use-single-flight"
import { cn } from "@/lib/utils"

type RateTrialData = {
  rateTrial: { id: string } & TrialReview
}

type RateSharedTrialData = {
  rateSharedTrial: { id: string; myRating: number | null }
}

type RateTrialVariables = {
  trialId: string
  rating: number
}

const RATE_TRIAL_MUTATION = `
  mutation RateTrial($trialId: ID!, $rating: Int!) {
    rateTrial(trialId: $trialId, rating: $rating) {
      id
      myRating
      otherReviewCount
      weightedAverageRating
    }
  }
`

const RATE_SHARED_TRIAL_MUTATION = `
  mutation RateSharedTrial($trialId: ID!, $rating: Int!) {
    rateSharedTrial(trialId: $trialId, rating: $rating) {
      id
      myRating
    }
  }
`

const STARS = [1, 2, 3, 4, 5]

type TrialRatingControlProps = {
  trialId: string
  rating: number | null
  shared?: boolean
  onRejected?: (error: CombinedError) => void
  onRated?: (review: Pick<TrialReview, "myRating"> & Partial<TrialReview>) => void
}

const TrialRatingControl = ({ trialId, rating, shared = false, onRated, onRejected }: TrialRatingControlProps) => {
  const [draft, setDraft] = useState<number | null>(null)
  const [submitting, setSubmitting] = useState(false)
  const [errorMessage, setErrorMessage] = useState<string | null>(null)
  const singleFlight = useSingleFlight()
  const [, rateTrial] = useMutation<RateTrialData & RateSharedTrialData, RateTrialVariables>(
    shared ? RATE_SHARED_TRIAL_MUTATION : RATE_TRIAL_MUTATION,
  )

  const shown = draft ?? rating

  const submit = () =>
    singleFlight(async () => {
      if (draft === null || draft === rating) {
        return
      }
      setSubmitting(true)
      setErrorMessage(null)
      try {
        const result = await rateTrial({ trialId, rating: draft })
        if (result.error) {
          onRejected?.(result.error)
          setErrorMessage(toUserFacingErrorMessage(result.error, "星の送信に失敗しました"))
          return
        }
        if (shared) {
          const rated = result.data?.rateSharedTrial
          if (rated) {
            onRated?.({ myRating: rated.myRating })
          }
          return
        }
        const rated = result.data?.rateTrial
        if (rated) {
          onRated?.({
            myRating: rated.myRating,
            otherReviewCount: rated.otherReviewCount,
            weightedAverageRating: rated.weightedAverageRating,
          })
        }
      } finally {
        setDraft(null)
        setSubmitting(false)
      }
    })

  return (
    <section data-slot="trial-rating-control" className="flex flex-col gap-2">
      <h2 className="text-sm font-medium">星をつける</h2>
      <div role="radiogroup" aria-label="この試行の星" className="flex">
        {STARS.map((value) => {
          const lit = shown !== null && value <= shown
          // roving tabindex: 点灯している最後の星（なければ先頭）だけが Tab で止まる
          const tabbable = value === Math.max(shown ?? 0, 1)
          return (
            <button
              key={value}
              type="button"
              role="radio"
              aria-checked={shown === value}
              aria-label={`星${value}`}
              disabled={submitting}
              tabIndex={tabbable ? 0 : -1}
              onClick={() => setDraft(value)}
              onKeyDown={(event) => {
                const step =
                  event.key === "ArrowRight" || event.key === "ArrowDown"
                    ? 1
                    : event.key === "ArrowLeft" || event.key === "ArrowUp"
                      ? -1
                      : 0
                if (step === 0) {
                  return
                }
                event.preventDefault()
                const index = (value - 1 + step + STARS.length) % STARS.length
                const group = event.currentTarget.parentElement
                group?.querySelectorAll<HTMLButtonElement>('[role="radio"]')[index]?.focus()
                setDraft(STARS[index])
              }}
              className={cn(
                "size-11 rounded-md text-3xl transition-colors hover:bg-muted disabled:opacity-50",
                lit ? "text-primary" : "text-muted-foreground",
              )}
            >
              {lit ? "★" : "☆"}
            </button>
          )
        })}
      </div>
      <div className="flex gap-2">
        <Button
          type="button"
          variant="outline"
          className="min-h-11 min-w-24"
          disabled={submitting}
          onClick={() => setDraft(0)}
        >
          クリア
        </Button>
        <Button
          type="button"
          className="min-h-11 min-w-24"
          disabled={submitting || draft === null || draft === rating}
          onClick={submit}
        >
          決定
        </Button>
      </div>
      {rating === null && <p className="text-xs text-muted-foreground">まだ星をつけていません</p>}
      {errorMessage && (
        <p role="alert" className="text-sm text-destructive">
          {errorMessage}
        </p>
      )}
    </section>
  )
}

export { TrialRatingControl }
export type { TrialRatingControlProps }
