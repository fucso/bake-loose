import { useMemo } from "react"
import { Navigate, Outlet, useLocation } from "react-router-dom"
import { Provider } from "urql"

import { LoadingSpinner } from "@/components/ui-states/LoadingSpinner"
import { useAuthClient, useAuthState } from "@/lib/auth"
import { createGraphqlClient } from "@/lib/graphql-client"
import { toLoginState } from "@/lib/login-redirect"

const usePerUserGraphqlClient = (uid: string | null) => {
  const auth = useAuthClient()
  return useMemo(() => (uid ? createGraphqlClient(auth.getIdToken) : null), [auth, uid])
}

const RequireAuth = () => {
  const state = useAuthState()
  const location = useLocation()
  const graphqlClient = usePerUserGraphqlClient(state.status === "signedIn" ? state.uid : null)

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
