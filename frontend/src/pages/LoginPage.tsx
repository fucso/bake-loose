import { useState } from 'react'
import { Navigate, useLocation } from 'react-router-dom'
import { ErrorState } from '@/components/ui-states/ErrorState'
import { Button } from '@/components/ui/button'
import { useAuth } from '@/lib/auth'

const LoginPage = () => {
  const { status, signInWithGoogle } = useAuth()
  const location = useLocation()
  const [failed, setFailed] = useState(false)

  const from = (location.state as { from?: string } | null)?.from ?? '/projects'

  if (status === 'signedIn') return <Navigate to={from} replace />

  const handleSignIn = async () => {
    setFailed(false)
    try {
      await signInWithGoogle()
    } catch {
      setFailed(true)
    }
  }

  return (
    <div className="flex min-h-screen flex-col items-center justify-center gap-8 p-8 font-sans">
      <h1 className="text-3xl font-bold">bake-loose</h1>
      <Button size="lg" onClick={handleSignIn} disabled={status === 'loading'}>
        Google でログイン
      </Button>
      {failed && <ErrorState message="ログインに失敗しました" />}
    </div>
  )
}

export default LoginPage
