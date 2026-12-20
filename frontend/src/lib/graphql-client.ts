import { cacheExchange, createClient, fetchExchange, makeOperation, mapExchange } from 'urql'

const DEFAULT_URL = 'http://localhost:8080/graphql'

type GraphqlClientOptions = {
  url?: string
  /** 送信ごとに呼ばれ、ログイン中なら ID トークンを返す。更新は SDK 側に任せる */
  getIdToken: () => Promise<string | null>
}

export const createGraphqlClient = ({ url = DEFAULT_URL, getIdToken }: GraphqlClientOptions) =>
  createClient({
    url,
    exchanges: [
      cacheExchange,
      // fetch の直前で、ログイン中のみ Authorization ヘッダーを付ける
      mapExchange({
        onOperation: async (operation) => {
          // トークン取得に失敗しても要求を止めない。ヘッダー無しで送り、backend の拒否をエラー表示に流す
          const token = await getIdToken().catch(() => null)
          if (!token) return operation
          const fetchOptions =
            typeof operation.context.fetchOptions === 'function'
              ? operation.context.fetchOptions()
              : (operation.context.fetchOptions ?? {})
          return makeOperation(operation.kind, operation, {
            ...operation.context,
            fetchOptions: {
              ...fetchOptions,
              headers: {
                ...(fetchOptions.headers as Record<string, string> | undefined),
                Authorization: `Bearer ${token}`,
              },
            },
          })
        },
      }),
      fetchExchange,
    ],
    preferGetMethod: false,
  })
