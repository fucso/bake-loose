import { useState, type ReactNode } from 'react'
import { Provider } from 'urql'

import { useAuth } from '@/lib/auth-context'
import type { AuthService } from '@/lib/auth-service'
import { createGraphqlClient } from '@/lib/graphql-client'

type GraphqlProviderProps = {
  children: ReactNode
}

type ClientScopeProps = GraphqlProviderProps & {
  getIdToken: AuthService['getIdToken']
}

const ClientScope = ({ getIdToken, children }: ClientScopeProps) => {
  const [client] = useState(() =>
    createGraphqlClient({ url: import.meta.env.VITE_GRAPHQL_ENDPOINT || undefined, getIdToken }),
  )
  return <Provider value={client}>{children}</Provider>
}

/**
 * ログイン中のアカウントに紐づく GraphQL クライアントを提供する。
 * アカウントが変わるとクライアント（とそのキャッシュ）を作り直し、前のアカウントのデータを見せない。
 */
const GraphqlProvider = ({ children }: GraphqlProviderProps) => {
  const { state, getIdToken } = useAuth()
  const uid = state.status === 'signedIn' ? state.uid : 'signed-out'

  return (
    <ClientScope key={uid} getIdToken={getIdToken}>
      {children}
    </ClientScope>
  )
}

export { GraphqlProvider }
