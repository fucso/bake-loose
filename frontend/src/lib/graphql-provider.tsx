import { useState, type ReactNode } from 'react'
import { Provider } from 'urql'
import { useAuth } from './auth'
import { createFirebaseGraphqlClient } from './graphql-client'

const ClientProvider = ({ children }: { children: ReactNode }) => {
  const [client] = useState(createFirebaseGraphqlClient)
  return <Provider value={client}>{children}</Provider>
}

// ユーザーが変わるたびに urql のキャッシュごとクライアントを作り直し、前のユーザーのデータを見せない
export const GraphqlProvider = ({ children }: { children: ReactNode }) => {
  const auth = useAuth()
  const uid = auth.status === 'signedIn' ? auth.user.uid : null
  return <ClientProvider key={uid ?? 'signed-out'}>{children}</ClientProvider>
}
