import { useMemo } from 'react'
import { Navigate, Outlet, useLocation } from 'react-router-dom'
import { Provider } from 'urql'
import { LoadingSpinner } from '@/components/ui-states/LoadingSpinner'
import { useAuth, type AuthUser } from '@/lib/auth'
import { createGraphqlClient } from '@/lib/graphql-client'

/** ログイン後に戻る URL を `/login` へ渡すときの location.state の形 */
export type LoginRedirectState = { from: string }

/**
 * ログイン済みのときだけ子ルートを表示する。未ログインなら `/login` へ移し、元の URL を渡す。
 * GraphQL クライアントはここで作る。ログアウトで子ルートごと破棄され、別アカウントへキャッシュが残らない。
 */
const RequireAuth = () => {
  const { state } = useAuth()
  const location = useLocation()

  if (state.status === 'loading') {
    return <LoadingSpinner message="読み込み中..." />
  }
  if (state.status === 'signedOut') {
    const redirectState: LoginRedirectState = {
      from: `${location.pathname}${location.search}${location.hash}`,
    }
    return <Navigate to="/login" replace state={redirectState} />
  }
  return <AuthenticatedOutlet user={state.user} />
}

const AuthenticatedOutlet = ({ user }: { user: AuthUser }) => {
  const client = useMemo(() => createGraphqlClient(user.getIdToken), [user])
  return (
    <Provider value={client}>
      <Outlet />
    </Provider>
  )
}

export default RequireAuth
