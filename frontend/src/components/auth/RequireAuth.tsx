import { useMemo } from "react"
import { Navigate, Outlet, useLocation } from "react-router-dom"
import { Provider } from "urql"

import { LoadingSpinner } from "@/components/ui-states/LoadingSpinner"
import { useAuthClient, useAuthState } from "@/lib/auth"
import { createGraphqlClient } from "@/lib/graphql-client"
import { toLoginState } from "@/lib/login-redirect"

/**
 * ログイン中だけ子ルートを表示するレイアウトルート。
 *
 * 未ログインなら開こうとした URL を添えて `/login` に移る。
 * GraphQL クライアントはここでユーザーごとに作る。ログアウト後や別ユーザーでの
 * ログイン後に、前のユーザーのキャッシュが表示されないようにするため。
 */
const RequireAuth = () => {
  const auth = useAuthClient()
  const state = useAuthState()
  const location = useLocation()
  const uid = state.status === "signedIn" ? state.uid : null
  const graphqlClient = useMemo(
    () => (uid ? createGraphqlClient(auth.getIdToken) : null),
    [auth, uid]
  )

  if (state.status === "loading") {
    return <LoadingSpinner message="ログイン状態を確認中..." className="min-h-svh" />
  }
  if (!graphqlClient) {
    return <Navigate to="/login" replace state={toLoginState(location)} />
  }
  return (
    <Provider value={graphqlClient}>
      <Outlet />
    </Provider>
  )
}

export default RequireAuth
