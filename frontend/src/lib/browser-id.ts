const BROWSER_ID_STORAGE_KEY = 'bake-loose.browser-id'
const BROWSER_ID_HEADER = 'X-Browser-Id'

// localStorage が使えない環境（プライベートモードなど）でも、同じページの間は同じ値を送る
let memoryBrowserId: string | null = null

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
