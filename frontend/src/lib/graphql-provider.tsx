import { useMemo, type ReactNode } from 'react'
import { Provider } from 'urql'
import { useAuth } from './auth-context'
import { auth } from './firebase'
import { createGraphqlClient } from './graphql-client'

/** 認証状態が変わるたびに Client を作り直し、前のユーザーのキャッシュを持ち越さない */
export const GraphqlProvider = ({ children }: { children: ReactNode }) => {
  const { state } = useAuth()
  const client = useMemo(
    () => createGraphqlClient({ getIdToken: async () => auth.currentUser?.getIdToken() }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- status の変化を作り直しの合図にする
    [state.status],
  )
  return <Provider value={client}>{children}</Provider>
}
