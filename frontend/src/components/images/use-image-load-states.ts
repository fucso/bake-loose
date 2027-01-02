import { useRef, useState } from "react"

import type { Image } from "@/lib/trial"

// source は読み込みに失敗したときの一覧の要素。一覧を取り直すと要素が作り直されるため、
// source と違う要素が届いたら（URL が同じでも）もう一度だけ読み込む
type LoadFailure = { source: Image }

// 画像の URL には期限があるため、表示済みの画像の読み込みの失敗は一覧の取り直しで回復を試みる。
// 取り直した後の失敗では取り直しを繰り返さない（壊れた画像で取り直し続けないため）
const useImageLoadStates = (onUrlExpired: () => void) => {
  const [failures, setFailures] = useState<ReadonlyMap<string, LoadFailure>>(new Map())
  // 一覧と拡大表示の失敗が再描画の前に続けて届くため、判定は ref で行う
  const failuresRef = useRef(failures)

  const update = (change: (next: Map<string, LoadFailure>) => void) => {
    const next = new Map(failuresRef.current)
    change(next)
    failuresRef.current = next
    setFailures(next)
  }

  return (image: Image) => ({
    failed: failures.get(image.id)?.source === image,
    onError: () => {
      const retried = failuresRef.current.has(image.id)
      update((next) => next.set(image.id, { source: image }))
      if (!retried) {
        onUrlExpired()
      }
    },
    onLoad: () => {
      if (failuresRef.current.has(image.id)) {
        update((next) => next.delete(image.id))
      }
    },
    retry: onUrlExpired,
  })
}

type ImageLoad = ReturnType<ReturnType<typeof useImageLoadStates>>

export { useImageLoadStates }
export type { ImageLoad }
