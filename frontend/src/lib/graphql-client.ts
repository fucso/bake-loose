import { cacheExchange, createClient, fetchExchange } from 'urql'

export type GetIdToken = () => Promise<string | null>

const GRAPHQL_TIMEOUT_MS = 15_000
const UPLOAD_TIMEOUT_MS = 120_000

// urql は fetch に自前の AbortSignal を渡すため fetchOptions の signal ではタイムアウトできない。
// また AbortError は結果にせず握りつぶすため、タイムアウトは別のエラーで reject する。
const createFetchWithTimeout =
  (timeoutMs: number, baseFetch: typeof fetch = (input, init) => fetch(input, init)): typeof fetch =>
  (input, init) => {
    const controller = new AbortController()
    const callerSignal = init?.signal
    const abortFromCaller = () => controller.abort()
    if (callerSignal?.aborted) {
      abortFromCaller()
    }
    callerSignal?.addEventListener('abort', abortFromCaller)

    return new Promise<Response>((resolve, reject) => {
      const timer = setTimeout(() => {
        controller.abort()
        reject(new Error(`GraphQL request timed out after ${timeoutMs}ms`))
      }, timeoutMs)

      baseFetch(input, { ...init, signal: controller.signal })
        .then(resolve, reject)
        .finally(() => {
          clearTimeout(timer)
          callerSignal?.removeEventListener('abort', abortFromCaller)
        })
    })
  }

// urql はファイルを含む変数を multipart（FormData）で送る。画像の送信は遅い回線で時間がかかるため、長く待つ
const createGraphqlFetch = (baseFetch: typeof fetch): typeof fetch => {
  const fetchRequest = createFetchWithTimeout(GRAPHQL_TIMEOUT_MS, baseFetch)
  const fetchUpload = createFetchWithTimeout(UPLOAD_TIMEOUT_MS, baseFetch)
  return (input, init) =>
    init?.body instanceof FormData ? fetchUpload(input, init) : fetchRequest(input, init)
}

const createFetchWithAuth =
  (getIdToken: GetIdToken): typeof fetch =>
  async (input, init) => {
    const token = await getIdToken()
    if (!token) return fetch(input, init)
    const headers = new Headers(init?.headers)
    headers.set('Authorization', `Bearer ${token}`)
    return fetch(input, { ...init, headers })
  }

const createGraphqlClient = (getIdToken: GetIdToken) =>
  createClient({
    url: import.meta.env.VITE_GRAPHQL_ENDPOINT || 'http://localhost:8080/graphql',
    exchanges: [cacheExchange, fetchExchange],
    fetch: createGraphqlFetch(createFetchWithAuth(getIdToken)),
    preferGetMethod: false,
  })

export { createFetchWithTimeout, createGraphqlClient, GRAPHQL_TIMEOUT_MS, UPLOAD_TIMEOUT_MS }
