import { cacheExchange, createClient, fetchExchange, makeOperation, type Exchange } from 'urql'
import { fromPromise, map, mergeMap, pipe } from 'wonka'

/**
 * 操作ごとに ID トークンを取得し、あれば `Authorization: Bearer` を付けて次の exchange へ渡す。
 * 取得に失敗したときはトークンなしで送り、サーバーの認証エラーとして画面に返す（保留のまま止めない）。
 */
const bearerTokenExchange =
  (getIdToken: () => Promise<string | null>): Exchange =>
  ({ forward }) =>
  (operations$) =>
    forward(
      pipe(
        operations$,
        mergeMap((operation) =>
          pipe(
            fromPromise(getIdToken().catch(() => null)),
            map((token) => {
              if (!token) return operation
              const fetchOptions =
                typeof operation.context.fetchOptions === 'function'
                  ? operation.context.fetchOptions()
                  : (operation.context.fetchOptions ?? {})
              return makeOperation(operation.kind, operation, {
                ...operation.context,
                fetchOptions: {
                  ...fetchOptions,
                  headers: { ...fetchOptions.headers, Authorization: `Bearer ${token}` },
                },
              })
            }),
          ),
        ),
      ),
    )

/**
 * `getIdToken` が返すトークンを、すべてのリクエストの `Authorization: Bearer` に付ける。
 * トークンは操作のたびに取得する（期限切れの更新は Firebase SDK が行う）。
 */
export const createGraphqlClient = (
  getIdToken: () => Promise<string | null>,
  fetchImpl?: typeof fetch,
) =>
  createClient({
    url: import.meta.env.VITE_GRAPHQL_ENDPOINT || 'http://localhost:8080/graphql',
    exchanges: [cacheExchange, bearerTokenExchange(getIdToken), fetchExchange],
    fetch: fetchImpl,
    preferGetMethod: false,
  })
