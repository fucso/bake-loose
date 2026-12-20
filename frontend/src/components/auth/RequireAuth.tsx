import { Navigate, Outlet, useLocation } from 'react-router-dom'
import { useAuth } from '@/lib/auth'

/** 未ログインなら /login へ移す。ログイン後に戻れるよう、元の場所を state に持たせる */
const RequireAuth = () => {
  const { state } = useAuth()
  const location = useLocation()

  if (state === 'loading') return null
  if (state === 'signedOut') return <Navigate to="/login" replace state={{ from: location }} />
  return <Outlet />
}

export default RequireAuth
