import { useState, type ReactNode } from 'react'
import { Provider } from 'urql'
import { useAuth } from './auth-context'
import { getFirebaseAuth } from './firebase'
import { createGraphqlClient } from './graphql-client'

type GraphqlProviderProps = {
  getIdToken?: () => Promise<string | null>
  fetch?: typeof fetch
  children: ReactNode
}

const getCurrentUserIdToken = async () => (await getFirebaseAuth().currentUser?.getIdToken()) ?? null

export const GraphqlProvider = ({
  getIdToken = getCurrentUserIdToken,
  fetch,
  children,
}: GraphqlProviderProps) => {
  const { status } = useAuth()
  const [session, setSession] = useState({ status, client: createGraphqlClient({ getIdToken, fetch }) })
  if (session.status !== status) {
    setSession({ status, client: createGraphqlClient({ getIdToken, fetch }) })
  }
  const { client } = session
  return <Provider value={client}>{children}</Provider>
}
