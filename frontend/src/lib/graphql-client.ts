import { cacheExchange, createClient, fetchExchange, makeOperation, mapExchange } from 'urql'

/** ログイン中のユーザーの ID トークンを返す。トークンの更新は Firebase SDK が行う */
export type GetIdToken = () => Promise<string>

/**
 * 全リクエストに `Authorization: Bearer <ID トークン>` を付ける GraphQL クライアントを作る。
 * トークンは送信のたびに取得する。期限切れの更新は `getIdToken` の実装（Firebase SDK）に任せる。
 */
export const createGraphqlClient = (getIdToken: GetIdToken) =>
  createClient({
    url: import.meta.env.VITE_GRAPHQL_ENDPOINT || 'http://localhost:8080/graphql',
    exchanges: [
      mapExchange({
        onOperation: async (operation) => {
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
        },
      }),
      cacheExchange,
      fetchExchange,
    ],
    preferGetMethod: false,
  })
