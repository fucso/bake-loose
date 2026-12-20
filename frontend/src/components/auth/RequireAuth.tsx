import { Navigate, Outlet, useLocation } from 'react-router-dom'

import { LoadingSpinner } from '@/components/ui-states/LoadingSpinner'
import { useAuth } from '@/lib/auth-context'

/** ログインしていなければ /login へ送る。ログイン後に戻れるよう元の場所を渡す */
const RequireAuth = () => {
  const { state } = useAuth()
  const location = useLocation()

  if (state.status === 'loading') {
    return <LoadingSpinner message="読み込み中..." />
  }
  if (state.status === 'signedOut') {
    return <Navigate to="/login" replace state={{ from: location }} />
  }
  return <Outlet />
}

export { RequireAuth }
