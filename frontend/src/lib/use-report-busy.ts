import { useEffect } from "react"

// 親は複数の子から受け取るため true と false を対で呼ぶ。処理中に子が消えても後始末で false を伝える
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
