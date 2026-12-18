import { Navigate, Outlet, useLocation } from 'react-router-dom'

import { LoadingSpinner } from '@/components/ui-states/LoadingSpinner'
import { useAuth } from './auth-context'

const RequireAuth = () => {
  const { loading, uid, signedOutByUser } = useAuth()
  const location = useLocation()

  if (loading) return <LoadingSpinner />
  if (!uid) return <Navigate to="/login" replace state={signedOutByUser ? undefined : { from: location }} />
  return <Outlet />
}

export { RequireAuth }
