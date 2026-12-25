import { useEffect, useReducer, useRef } from "react"
import { useMutation } from "urql"

import { toUserFacingErrorMessage } from "@/lib/graphql-error"
import { resizeToJpeg, UnsupportedImageError } from "@/lib/image-resize"
import type { Image, ImageTarget } from "@/lib/trial"

const ADD_TRIAL_IMAGE_MUTATION = `
  mutation AddTrialImage($trialId: ID!, $image: Upload!) {
    addTrialImage(trialId: $trialId, image: $image) {
      id
      url
    }
  }
`

const ADD_STEP_IMAGE_MUTATION = `
  mutation AddStepImage($trialId: ID!, $stepId: ID!, $image: Upload!) {
    addStepImage(trialId: $trialId, stepId: $stepId, image: $image) {
      id
      url
    }
  }
`

type UploadFailure = { kind: "failed"; reason: "unsupported" | "error"; message: string }

type UploadState =
  | { kind: "waiting" }
  | { kind: "sending" }
  | UploadFailure
  | { kind: "sent"; image: Image }

type UploadEntry = {
  localId: string
  file: File
  state: UploadState
}

type UploadAction =
  | { type: "added"; entries: UploadEntry[] }
  | { type: "changed"; localId: string; state: UploadState }
  | { type: "dismissed"; localId: string }
  | { type: "listed"; imageIds: Set<string> }

const uploadsReducer = (entries: UploadEntry[], action: UploadAction): UploadEntry[] => {
  switch (action.type) {
    case "added":
      return [...entries, ...action.entries]
    case "changed":
      return entries.map((entry) =>
        entry.localId === action.localId ? { ...entry, state: action.state } : entry
      )
    case "dismissed":
      return entries.filter((entry) => entry.localId !== action.localId)
    case "listed": {
      const rest = entries.filter(
        ({ state }) => !(state.kind === "sent" && action.imageIds.has(state.image.id))
      )
      return rest.length === entries.length ? entries : rest
    }
  }
}

type UseImageUploadsArgs = {
  target: ImageTarget
  /** サーバーの一覧。送信済みの画像がここに現れたら、手元の控えを捨てる */
  images: Image[]
  onChanged: () => void
}

const useImageUploads = ({ target, images, onChanged }: UseImageUploadsArgs) => {
  const [entries, dispatch] = useReducer(uploadsReducer, [])
  const nextLocalId = useRef(0)
  const sendingRef = useRef(false)
  const [, addTrialImage] = useMutation<{ addTrialImage: Image }>(ADD_TRIAL_IMAGE_MUTATION)
  const [, addStepImage] = useMutation<{ addStepImage: Image }>(ADD_STEP_IMAGE_MUTATION)

  useEffect(() => {
    dispatch({ type: "listed", imageIds: new Set(images.map((image) => image.id)) })
  }, [images, entries])

  // 選んだ順に 1 枚ずつ送る
  const next = entries.some((entry) => entry.state.kind === "sending")
    ? undefined
    : entries.find((entry) => entry.state.kind === "waiting")

  useEffect(() => {
    if (!next || sendingRef.current) {
      return
    }
    sendingRef.current = true
    const { localId, file } = next
    dispatch({ type: "changed", localId, state: { kind: "sending" } })

    const failed = (reason: UploadFailure["reason"], message: string): UploadState => ({
      kind: "failed",
      reason,
      message,
    })

    const upload = async (image: File) => {
      if (target.kind === "trial") {
        const { data, error } = await addTrialImage({ trialId: target.trialId, image })
        return { sent: data?.addTrialImage, error }
      }
      const { trialId, stepId } = target
      const { data, error } = await addStepImage({ trialId, stepId, image })
      return { sent: data?.addStepImage, error }
    }

    const send = async (): Promise<UploadState> => {
      try {
        const { sent, error } = await upload(await resizeToJpeg(file))
        if (error || !sent) {
          // サーバーが拒否した場合は、手元の一覧が古い可能性があるため取り直す
          if (error?.graphQLErrors.length) {
            onChanged()
          }
          const fallback = "画像の送信に失敗しました"
          return failed("error", toUserFacingErrorMessage(error, fallback) ?? fallback)
        }
        onChanged()
        return { kind: "sent", image: sent }
      } catch (error) {
        return error instanceof UnsupportedImageError
          ? failed("unsupported", error.message)
          : failed("error", "画像の送信に失敗しました")
      }
    }

    void send().then((state) => {
      sendingRef.current = false
      dispatch({ type: "changed", localId, state })
    })
  }, [next, target, onChanged, addTrialImage, addStepImage])

  const add = (files: File[]) =>
    dispatch({
      type: "added",
      entries: files.map((file) => ({
        localId: String(nextLocalId.current++),
        file,
        state: { kind: "waiting" },
      })),
    })
  const retry = (localId: string) =>
    dispatch({ type: "changed", localId, state: { kind: "waiting" } })
  const dismiss = (localId: string) => dispatch({ type: "dismissed", localId })

  return { entries, add, retry, dismiss }
}

export { useImageUploads }
export type { UploadEntry }
