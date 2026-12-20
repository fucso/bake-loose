import { Navigate, Outlet, useLocation } from 'react-router-dom'
import { LoadingSpinner } from '@/components/ui-states/LoadingSpinner'
import { useAuth } from '@/lib/auth-context'

const RequireAuth = () => {
  const { status } = useAuth()
  const location = useLocation()

  if (status === 'loading') return <LoadingSpinner />
  if (status === 'signedOut') return <Navigate to="/login" replace state={{ from: location }} />
  return <Outlet />
}

export default RequireAuth
