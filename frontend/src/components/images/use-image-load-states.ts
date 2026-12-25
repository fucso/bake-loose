import { useRef, useState } from "react"

import type { Image } from "@/lib/trial"

// 記録が無い画像は、まだ読み込みに失敗していない
type LoadState =
  | { kind: "refreshing"; staleUrl: string }
  | { kind: "retrying" }
  | { kind: "failed"; url: string }

// 画像の URL には期限があるため、読み込みの失敗は一度だけ URL の取り直しで回復を試みる。
// 取り直しても失敗するなら表示をあきらめる（URL が変わるたびに取り直すと、壊れた画像で繰り返し続ける）
const useImageLoadStates = (onUrlExpired: () => void) => {
  const [states, setStates] = useState<ReadonlyMap<string, LoadState>>(new Map())
  // 一覧と拡大表示の失敗が再描画の前に続けて届くため、判定は ref で行う
  const statesRef = useRef(states)

  const set = (id: string, state: LoadState | null) => {
    const next = new Map(statesRef.current)
    if (state) {
      next.set(id, state)
    } else {
      next.delete(id)
    }
    statesRef.current = next
    setStates(next)
  }

  return (image: Image) => {
    const state = states.get(image.id)
    return {
      failed: state?.kind === "failed" && state.url === image.url,
      onError: () => {
        const current = statesRef.current.get(image.id)
        if (!current) {
          set(image.id, { kind: "refreshing", staleUrl: image.url })
          onUrlExpired()
        } else if (current.kind !== "refreshing" || current.staleUrl !== image.url) {
          set(image.id, { kind: "failed", url: image.url })
        }
      },
      onLoad: () => {
        if (statesRef.current.has(image.id)) {
          set(image.id, null)
        }
      },
      retry: () => {
        set(image.id, { kind: "retrying" })
        onUrlExpired()
      },
    }
  }
}

type ImageLoad = ReturnType<ReturnType<typeof useImageLoadStates>>

export { useImageLoadStates }
export type { ImageLoad }
