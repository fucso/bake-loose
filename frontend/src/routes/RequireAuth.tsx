import { Navigate, Outlet, useLocation } from 'react-router-dom'
import { LoadingSpinner } from '@/components/ui-states/LoadingSpinner'
import { useAuth } from '@/lib/auth'

const RequireAuth = () => {
  const auth = useAuth()
  const location = useLocation()

  if (auth.status === 'loading') return <LoadingSpinner />
  if (auth.status === 'signedOut') {
    return <Navigate to="/login" replace state={{ from: location }} />
  }
  return <Outlet />
}

export default RequireAuth
