import { useCallback, useRef } from "react"

/**
 * 非同期処理の同時実行を防ぐ。実行中に呼ばれた処理は破棄し、`undefined` を返す。
 *
 * `disabled` は次の描画まで効かないため、同一 tick の二重送信は描画に頼らず ref で防ぐ。
 */
const useSingleFlight = () => {
  const inFlightRef = useRef(false)

  return useCallback(async <T>(task: () => Promise<T>): Promise<T | undefined> => {
    if (inFlightRef.current) {
      return undefined
    }
    inFlightRef.current = true
    try {
      return await task()
    } finally {
      inFlightRef.current = false
    }
  }, [])
}

export { useSingleFlight }
