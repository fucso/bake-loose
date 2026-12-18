import { cacheExchange, createClient, fetchExchange } from 'urql'

const GRAPHQL_TIMEOUT_MS = 15_000

/**
 * 指定時間内に応答が無いリクエストを中断し、通常のネットワークエラーとして reject する fetch を作る。
 *
 * urql は fetch 用の `AbortSignal` を自前で差し込むため、`fetchOptions` の `signal` では
 * タイムアウトを設けられない。また `AbortError` は urql が結果として返さず握りつぶすため、
 * タイムアウトは `AbortError` 以外のエラーで reject し、エラー結果に乗せる。
 */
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

const graphqlClient = createClient({
  url: import.meta.env.VITE_GRAPHQL_ENDPOINT || 'http://localhost:8080/graphql',
  exchanges: [cacheExchange, fetchExchange],
  fetch: createFetchWithTimeout(GRAPHQL_TIMEOUT_MS),
  preferGetMethod: false,
})

export { createFetchWithTimeout, GRAPHQL_TIMEOUT_MS, graphqlClient }
