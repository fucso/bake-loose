import { cacheExchange, createClient, fetchExchange, makeOperation, mapExchange } from 'urql'

import type { AuthClient } from './auth'

export const createGraphqlClient = (getIdToken: AuthClient['getIdToken']) =>
  createClient({
    url: import.meta.env.VITE_GRAPHQL_ENDPOINT || 'http://localhost:8080/graphql',
    exchanges: [
      cacheExchange,
      // キャッシュに当たった操作はトークンの取得を待たせないよう、cacheExchange の後ろに置く
      mapExchange({
        onOperation: async (operation) => {
          const token = await getIdToken().catch(() => null)
          if (!token) {
            return operation
          }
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
      fetchExchange,
    ],
    preferGetMethod: false,
  })
