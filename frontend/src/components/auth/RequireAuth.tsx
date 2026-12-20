import { Navigate, Outlet, useLocation } from 'react-router-dom'
import { LoadingSpinner } from '@/components/ui-states/LoadingSpinner'
import { useAuth } from '@/lib/auth-context'

const RequireAuth = () => {
  const { state } = useAuth()
  const location = useLocation()

  switch (state.status) {
    case 'loading':
      return <LoadingSpinner />
    case 'signedOut':
      return <Navigate to="/login" replace state={{ from: location }} />
    case 'signedIn':
      return <Outlet />
  }
}

export default RequireAuth
