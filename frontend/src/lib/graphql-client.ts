import { cacheExchange, createClient, fetchExchange } from 'urql'

const GRAPHQL_TIMEOUT_MS = 15_000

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

export type GetIdToken = () => Promise<string | null>

const createAuthorizedFetch =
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
    fetch: createFetchWithTimeout(GRAPHQL_TIMEOUT_MS, createAuthorizedFetch(getIdToken)),
    preferGetMethod: false,
  })

export { createFetchWithTimeout, createGraphqlClient, GRAPHQL_TIMEOUT_MS }
