import { cacheExchange, createClient, fetchExchange } from 'urql'
import { getFirebaseAuth } from './firebase'

type GraphqlClientOptions = {
  getIdToken: () => Promise<string | null>
  fetch?: typeof fetch
}

export const createGraphqlClient = ({
  getIdToken,
  fetch: baseFetch = (...args) => fetch(...args),
}: GraphqlClientOptions) =>
  createClient({
    url: import.meta.env.VITE_GRAPHQL_ENDPOINT || 'http://localhost:8080/graphql',
    exchanges: [cacheExchange, fetchExchange],
    preferGetMethod: false,
    fetch: async (input, init) => {
      const token = await getIdToken()
      const headers = new Headers(init?.headers)
      if (token) headers.set('Authorization', `Bearer ${token}`)
      return baseFetch(input, { ...init, headers })
    },
  })

export const graphqlClient = createGraphqlClient({
  getIdToken: async () => (await getFirebaseAuth().currentUser?.getIdToken()) ?? null,
})
