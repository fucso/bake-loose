import { useState } from 'react'
import { Navigate, useLocation, type Location } from 'react-router-dom'
import { Button } from '@/components/ui/button'
import { useAuth } from '@/lib/auth-context'

const LoginPage = () => {
  const { state, signIn } = useAuth()
  const location = useLocation()
  const [error, setError] = useState<string | null>(null)

  if (state.status === 'signedIn') {
    const from = (location.state as { from?: Location } | null)?.from
    return <Navigate to={from ? `${from.pathname}${from.search}${from.hash}` : '/projects'} replace />
  }

  const handleSignIn = async () => {
    setError(null)
    try {
      await signIn()
    } catch {
      setError('ログインに失敗しました。もう一度お試しください。')
    }
  }

  return (
    <div className="flex min-h-screen flex-col items-center justify-center gap-6 p-8 font-sans">
      <img src="/pwa-192x192.png" alt="bake-loose" className="size-24" />
      <Button size="lg" onClick={handleSignIn} disabled={state.status === 'loading'}>
        Google でログイン
      </Button>
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
    </div>
  )
}

export default LoginPage
