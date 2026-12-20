import { Navigate, Outlet, useLocation } from 'react-router-dom'
import { LoadingSpinner } from '@/components/ui-states/LoadingSpinner'
import { useAuth } from '@/lib/auth'

/** 未ログインなら、開こうとしていた URL を覚えたうえで /login へ移す */
const RequireAuth = () => {
  const { status } = useAuth()
  const location = useLocation()

  if (status === 'loading') return <LoadingSpinner />
  if (status === 'signedOut') {
    const from = location.pathname + location.search + location.hash
    return <Navigate to="/login" replace state={{ from }} />
  }
  return <Outlet />
}

export default RequireAuth
