import { cacheExchange, createClient, fetchExchange } from 'urql'
import { auth } from './firebase'

type GraphqlClientOptions = {
  /** ログイン中は ID トークンを返す。リフレッシュは SDK 任せなので毎リクエスト呼ぶ */
  getIdToken: () => Promise<string | null | undefined>
  fetch?: typeof fetch
}

export const createGraphqlClient = ({ getIdToken, fetch: baseFetch }: GraphqlClientOptions) =>
  createClient({
    url: import.meta.env.VITE_GRAPHQL_ENDPOINT || 'http://localhost:8080/graphql',
    exchanges: [cacheExchange, fetchExchange],
    preferGetMethod: false,
    fetch: async (input, init) => {
      const token = await getIdToken()
      const headers = new Headers(init?.headers)
      if (token) headers.set('Authorization', `Bearer ${token}`)
      return (baseFetch ?? fetch)(input, { ...init, headers })
    },
  })

export const graphqlClient = createGraphqlClient({
  getIdToken: async () => auth.currentUser?.getIdToken(),
})
