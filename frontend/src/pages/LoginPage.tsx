import { useState } from 'react'
import { Navigate, useLocation } from 'react-router-dom'
import { Button } from '@/components/ui/button'
import { useAuth } from '@/lib/auth'
import type { LoginRedirectState } from '@/routes/RequireAuth'

const LoginPage = () => {
  const { state, signInWithGoogle } = useAuth()
  const location = useLocation()
  const [signingIn, setSigningIn] = useState(false)
  const [failed, setFailed] = useState(false)

  if (state.status === 'signedIn') {
    const from = (location.state as Partial<LoginRedirectState> | null)?.from
    return <Navigate to={from ?? '/'} replace />
  }

  const handleSignIn = async () => {
    setSigningIn(true)
    setFailed(false)
    try {
      await signInWithGoogle()
    } catch {
      setFailed(true)
    } finally {
      setSigningIn(false)
    }
  }

  return (
    <div className="flex min-h-screen flex-col items-center justify-center gap-8 p-8 font-sans">
      <h1 className="text-3xl font-bold">bake-loose</h1>
      <Button size="lg" onClick={handleSignIn} disabled={state.status === 'loading' || signingIn}>
        Google でログイン
      </Button>
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          ログインに失敗しました。もう一度お試しください
        </p>
      )}
    </div>
  )
}

export default LoginPage
