import { useRef, useState } from "react"
import { useMutation } from "urql"

import { toUserFacingErrorMessage } from "@/lib/graphql-error"
import type { TrialReview } from "@/lib/trial"
import { cn } from "@/lib/utils"

type RateTrialData = {
  rateTrial: { id: string } & TrialReview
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

const RATINGS = [0, 1, 2, 3, 4, 5]

type TrialRatingControlProps = {
  trialId: string
  /** 自分の星。未レビューは null（星0とは別） */
  rating: number | null
  /** 送信に成功したときに、サーバーが返した最新の集計を渡す */
  onRated?: (review: TrialReview) => void
}

/** 完成した Trial に星 0〜5 をつける。ラジオグループなのでキーボード（矢印キー）でも操作できる */
const TrialRatingControl = ({ trialId, rating, onRated }: TrialRatingControlProps) => {
  // 送信中だけ選んだ星を見せ、失敗したら送信前の表示（rating）に戻す
  const [pendingRating, setPendingRating] = useState<number | null>(null)
  const [errorMessage, setErrorMessage] = useState<string | null>(null)
  const inFlightRef = useRef(false)
  const [, rateTrial] = useMutation<RateTrialData, RateTrialVariables>(RATE_TRIAL_MUTATION)

  const shown = pendingRating ?? rating

  const handleSelect = async (next: number) => {
    if (inFlightRef.current || next === rating) {
      return
    }
    inFlightRef.current = true
    setPendingRating(next)
    setErrorMessage(null)
    try {
      const result = await rateTrial({ trialId, rating: next })
      if (result.error) {
        setErrorMessage(toUserFacingErrorMessage(result.error, "星の送信に失敗しました"))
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
      setPendingRating(null)
      inFlightRef.current = false
    }
  }

  return (
    <section data-slot="trial-rating-control" className="flex flex-col gap-2">
      <h2 className="text-sm font-medium">星をつける</h2>
      <div
        role="radiogroup"
        aria-label="この試行の星"
        className="flex flex-wrap gap-2"
      >
        {RATINGS.map((value) => {
          const selected = shown === value
          // roving tabindex: 選択中（未レビューなら先頭）だけが Tab で止まる
          const tabbable = shown === null ? value === 0 : selected
          return (
            <button
              key={value}
              type="button"
              role="radio"
              aria-checked={selected}
              aria-label={`星${value}`}
              tabIndex={tabbable ? 0 : -1}
              onClick={() => handleSelect(value)}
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
                const nextValue = (value + step + RATINGS.length) % RATINGS.length
                const group = event.currentTarget.parentElement
                group?.querySelectorAll<HTMLButtonElement>('[role="radio"]')[nextValue]?.focus()
                handleSelect(nextValue)
              }}
              className={cn(
                "min-h-11 min-w-11 rounded-md border px-3 text-sm font-medium transition-colors",
                selected
                  ? "border-primary bg-primary text-primary-foreground"
                  : "border-border bg-card hover:bg-muted",
              )}
            >
              ★{value}
            </button>
          )
        })}
      </div>
      {shown === null && <p className="text-xs text-muted-foreground">まだ星をつけていません</p>}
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
