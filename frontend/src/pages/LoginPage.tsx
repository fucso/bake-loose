import { Navigate, useLocation, type Location } from 'react-router-dom'
import { Button } from '@/components/ui/button'
import { LoadingSpinner } from '@/components/ui-states/LoadingSpinner'
import { useAuth } from '@/lib/auth-context'

const LoginPage = () => {
  const auth = useAuth()
  const location = useLocation()

  if (auth.status === 'loading') return <LoadingSpinner />

  if (auth.status === 'signedIn') {
    const from = (location.state as { from?: Location } | null)?.from
    const destination = from ? `${from.pathname}${from.search}${from.hash}` : '/projects'
    return <Navigate to={destination} replace />
  }

  return (
    <div className="flex min-h-screen flex-col items-center justify-center gap-8 font-sans">
      <h1 className="text-2xl font-bold">bake-loose</h1>
      <Button size="lg" onClick={() => void auth.signIn()}>
        Google でログイン
      </Button>
    </div>
  )
}

export default LoginPage
