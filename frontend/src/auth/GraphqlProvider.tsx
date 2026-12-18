import { useMemo, type ReactNode } from 'react'
import { Provider } from 'urql'

import { auth } from '@/lib/firebase'
import { createGraphqlClient } from '@/lib/graphql-client'
import { useAuth } from './auth-context'

/** ユーザーごとに urql の Client（キャッシュ）を作り直し、別ユーザーのデータが残らないようにする */
const GraphqlProvider = ({ children }: { children: ReactNode }) => {
  const { uid } = useAuth()
  // eslint-disable-next-line react-hooks/exhaustive-deps -- uid が変わったときにキャッシュを捨てる
  const client = useMemo(() => createGraphqlClient(async () => (await auth.currentUser?.getIdToken()) ?? null), [uid])
  return <Provider value={client}>{children}</Provider>
}

export { GraphqlProvider }
