import { cacheExchange, createClient, fetchExchange } from 'urql'
import { firebaseAuth } from './firebase'

type CreateGraphqlClientOptions = {
  url: string
  getIdToken: () => Promise<string | undefined>
  fetch?: typeof fetch
}

/** `getIdToken` がトークンを返すとき、すべてのリクエストに `Authorization: Bearer` を付ける */
export const createGraphqlClient = ({
  url,
  getIdToken,
  fetch: baseFetch = (...args) => fetch(...args),
}: CreateGraphqlClientOptions) =>
  createClient({
    url,
    exchanges: [cacheExchange, fetchExchange],
    preferGetMethod: false,
    fetch: async (input, init) => {
      const token = await getIdToken()
      const headers = new Headers(init?.headers)
      if (token) headers.set('Authorization', `Bearer ${token}`)
      return baseFetch(input, { ...init, headers })
    },
  })

const graphqlUrl = import.meta.env.VITE_GRAPHQL_ENDPOINT || 'http://localhost:8080/graphql'

export const createAppGraphqlClient = () =>
  createGraphqlClient({
    url: graphqlUrl,
    getIdToken: async () => firebaseAuth.currentUser?.getIdToken(),
  })
