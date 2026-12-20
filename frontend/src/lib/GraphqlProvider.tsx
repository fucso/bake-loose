import { useMemo, type ReactNode } from 'react'
import { Provider } from 'urql'
import { useAuth, type AuthPort } from './auth'
import { createGraphqlClient } from './graphql-client'

/**
 * ログイン状態が変わるたびに GraphQL クライアントを作り直す。
 * キャッシュはユーザーを区別しないため、ログアウト後に別のユーザーへ前のユーザーのデータを見せないようにする。
 */
export const GraphqlProvider = ({
  auth,
  fetchImpl,
  children,
}: {
  auth: AuthPort
  fetchImpl?: typeof fetch
  children: ReactNode
}) => {
  const { status } = useAuth()
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const client = useMemo(() => createGraphqlClient(auth.getIdToken, fetchImpl), [auth, fetchImpl, status])
  return <Provider value={client}>{children}</Provider>
}
