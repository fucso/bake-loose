import { useState } from 'react'
import { Navigate, useLocation } from 'react-router-dom'
import { Button } from '@/components/ui/button'
import { ErrorState } from '@/components/ui-states/ErrorState'
import { LoadingSpinner } from '@/components/ui-states/LoadingSpinner'
import { useAuth } from '@/lib/auth'

const LoginPage = () => {
  const auth = useAuth()
  const location = useLocation()
  const [error, setError] = useState<string | null>(null)

  if (auth.status === 'loading') return <LoadingSpinner />
  if (auth.status === 'signedIn') {
    const from = (location.state as { from?: { pathname: string; search?: string; hash?: string } } | null)?.from
    const target = from ? `${from.pathname}${from.search ?? ''}${from.hash ?? ''}` : '/projects'
    return <Navigate to={target} replace />
  }

  const handleSignIn = async () => {
    setError(null)
    try {
      await auth.signInWithGoogle()
    } catch {
      setError('ログインに失敗しました。もう一度お試しください')
    }
  }

  return (
    <div className="flex min-h-screen flex-col items-center justify-center gap-8 p-8 font-sans">
      <span className="text-2xl font-bold">bake-loose</span>
      <Button onClick={handleSignIn}>Google でログイン</Button>
      {error && <ErrorState message={error} className="py-0" />}
    </div>
  )
}

export default LoginPage
