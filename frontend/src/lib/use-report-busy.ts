import { useEffect } from "react"

/**
 * 処理中かどうかを親へ伝える。親は複数の子から受け取るため、true 側は `true` と `false` を
 * 対で呼ぶ。処理中のまま子が消えた場合も、後始末で `false` を伝えて親に取り残さない。
 */
const useReportBusy = (busy: boolean, onBusyChange: ((busy: boolean) => void) | undefined) => {
  useEffect(() => {
    if (!busy || !onBusyChange) {
      return
    }
    onBusyChange(true)
    return () => onBusyChange(false)
  }, [busy, onBusyChange])
}

export { useReportBusy }
