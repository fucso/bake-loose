const BROWSER_ID_STORAGE_KEY = 'bake-loose.browser-id'
const BROWSER_ID_HEADER = 'X-Browser-Id'

// localStorage が使えない環境（プライベートモードなど）でも、同じページの間は同じ値を送る
let memoryBrowserId: string | null = null

/** このブラウザの識別子。初回に UUID を作って localStorage に保存し、以降は同じ値を返す */
const getBrowserId = (): string => {
  try {
    const stored = localStorage.getItem(BROWSER_ID_STORAGE_KEY)
    if (stored) return stored
    const created = memoryBrowserId ?? crypto.randomUUID()
    localStorage.setItem(BROWSER_ID_STORAGE_KEY, created)
    return created
  } catch {
    memoryBrowserId ??= crypto.randomUUID()
    return memoryBrowserId
  }
}

export { BROWSER_ID_HEADER, BROWSER_ID_STORAGE_KEY, getBrowserId }
