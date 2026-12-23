const BROWSER_ID_STORAGE_KEY = 'bake-loose.browser-id'
const BROWSER_ID_HEADER = 'X-Browser-Id'

// localStorage が使えない環境（プライベートモードなど）でも、同じページの間は同じ値を送る
// crypto.randomUUID は HTTPS と localhost 以外（LAN の IP で開いた dev サーバーなど）では未定義
const createId = (): string =>
  typeof crypto.randomUUID === 'function'
    ? crypto.randomUUID()
    : '10000000-1000-4000-8000-100000000000'.replace(/[018]/g, (c) =>
        (Number(c) ^ (crypto.getRandomValues(new Uint8Array(1))[0] & (15 >> (Number(c) / 4)))).toString(16),
      )

let memoryBrowserId: string | null = null

const getBrowserId = (): string => {
  try {
    const stored = localStorage.getItem(BROWSER_ID_STORAGE_KEY)
    if (stored) return stored
    const created = memoryBrowserId ?? createId()
    localStorage.setItem(BROWSER_ID_STORAGE_KEY, created)
    return created
  } catch {
    memoryBrowserId ??= createId()
    return memoryBrowserId
  }
}

export { BROWSER_ID_HEADER, BROWSER_ID_STORAGE_KEY, getBrowserId }
