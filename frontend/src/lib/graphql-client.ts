import { cacheExchange, createClient, fetchExchange } from 'urql'
import { firebaseAuth } from './firebase'

type GetIdToken = () => Promise<string | undefined>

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

// getIdToken は期限切れ間近のトークンを SDK が自動で更新する
export const createFirebaseGraphqlClient = () =>
  createGraphqlClient(async () => firebaseAuth.currentUser?.getIdToken())
