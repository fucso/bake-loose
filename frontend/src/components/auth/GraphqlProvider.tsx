import { useMemo, type ReactNode } from 'react'
import { Provider, type Client } from 'urql'
import { useAuth } from '@/lib/auth'

/** ログイン状態が変わるたびにクライアントを作り直し、前のユーザーのキャッシュを持ち越さない */
const GraphqlProvider = ({
  createClient,
  children,
}: {
  createClient: () => Client
  children: ReactNode
}) => {
  const { state } = useAuth()
  const client = useMemo(createClient, [createClient, state])
  return <Provider value={client}>{children}</Provider>
}

export default GraphqlProvider
