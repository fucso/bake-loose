import { useState } from 'react'
import { Navigate, useLocation } from 'react-router-dom'

import { Button } from '@/components/ui/button'
import { useAuth } from '@/lib/auth-context'

type LoginLocationState = { from?: { pathname: string; search?: string; hash?: string } } | null

const LoginPage = () => {
  const { state, signInWithGoogle } = useAuth()
  const location = useLocation()
  const [failed, setFailed] = useState(false)

  if (state.status === 'signedIn') {
    const from = (location.state as LoginLocationState)?.from
    const to = from ? `${from.pathname}${from.search ?? ''}${from.hash ?? ''}` : '/'
    return <Navigate to={to} replace />
  }

  const handleLogin = async () => {
    setFailed(false)
    try {
      await signInWithGoogle()
    } catch {
      setFailed(true)
    }
  }

  return (
    <main className="flex min-h-screen flex-col items-center justify-center gap-8 p-8 font-sans">
      <div className="flex flex-col items-center gap-3">
        <img src="/pwa-192x192.png" alt="" className="size-20 rounded-2xl" />
        <h1 className="text-2xl font-bold">bake-loose</h1>
      </div>
      <Button size="lg" onClick={handleLogin} disabled={state.status === 'loading'}>
        Google でログイン
      </Button>
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          ログインできませんでした。もう一度お試しください
        </p>
      )}
    </main>
  )
}

export default LoginPage
