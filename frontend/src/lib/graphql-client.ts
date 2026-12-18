import { cacheExchange, createClient, fetchExchange } from 'urql'

/** ログイン中なら ID トークンを返し、未ログインなら null を返す */
export type GetIdToken = () => Promise<string | null>

export const createGraphqlClient = (getIdToken: GetIdToken) =>
  createClient({
    url: import.meta.env.VITE_GRAPHQL_ENDPOINT || 'http://localhost:8080/graphql',
    exchanges: [cacheExchange, fetchExchange],
    preferGetMethod: false,
    fetch: async (input, init) => {
      const token = await getIdToken()
      if (!token) return fetch(input, init)
      const headers = new Headers(init?.headers)
      headers.set('Authorization', `Bearer ${token}`)
      return fetch(input, { ...init, headers })
    },
  })
