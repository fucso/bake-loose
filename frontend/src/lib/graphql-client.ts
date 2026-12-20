import {
  cacheExchange,
  createClient,
  fetchExchange,
  makeErrorResult,
  makeOperation,
  type Exchange,
  type Operation,
  type OperationResult,
} from 'urql'
import { filter, fromPromise, makeSubject, merge, mergeMap, pipe } from 'wonka'

/** ログイン中のユーザーの ID トークンを返す。トークンの更新は Firebase SDK が行う */
export type GetIdToken = () => Promise<string>

/**
 * 全リクエストに `Authorization: Bearer <ID トークン>` を付ける。
 * トークンの取得に失敗したら、リクエストを送らずにその operation をエラー結果で終わらせる。
 */
const authExchange =
  (getIdToken: GetIdToken): Exchange =>
  ({ forward }) =>
  (operations$) => {
    const failures = makeSubject<OperationResult>()

    const withToken = async (operation: Operation): Promise<Operation | null> => {
      if (operation.kind === 'teardown') {
        return operation
      }
      try {
        const token = await getIdToken()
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
      } catch (error) {
        failures.next(makeErrorResult(operation, error as Error))
        return null
      }
    }

    const authorized$ = pipe(
      operations$,
      mergeMap((operation) => fromPromise(withToken(operation))),
      filter((operation): operation is Operation => operation !== null),
    )
    return merge([forward(authorized$), failures.source])
  }

/**
 * 全リクエストに ID トークンを付ける GraphQL クライアントを作る。
 * トークンは送信のたびに取得する。期限切れの更新は `getIdToken` の実装（Firebase SDK）に任せる。
 */
export const createGraphqlClient = (getIdToken: GetIdToken) =>
  createClient({
    url: import.meta.env.VITE_GRAPHQL_ENDPOINT || 'http://localhost:8080/graphql',
    exchanges: [authExchange(getIdToken), cacheExchange, fetchExchange],
    preferGetMethod: false,
  })
