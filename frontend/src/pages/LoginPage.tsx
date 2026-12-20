import { useState } from 'react'
import { Navigate, useLocation } from 'react-router-dom'
import { Button } from '@/components/ui/button'
import { useAuth } from '@/lib/auth'

type LocationState = { from?: { pathname: string; search?: string; hash?: string } } | null

const LoginPage = () => {
  const { state, signIn } = useAuth()
  const location = useLocation()
  const [failed, setFailed] = useState(false)

  if (state === 'signedIn') {
    const from = (location.state as LocationState)?.from
    const to = from ? `${from.pathname}${from.search ?? ''}${from.hash ?? ''}` : '/'
    return <Navigate to={to} replace />
  }

  const handleSignIn = async () => {
    setFailed(false)
    try {
      await signIn()
    } catch {
      setFailed(true)
    }
  }

  return (
    <div className="flex min-h-screen flex-col items-center justify-center gap-6 font-sans">
      <h1 className="text-xl font-bold">bake-loose</h1>
      <Button onClick={handleSignIn} disabled={state === 'loading'}>
        Google でログイン
      </Button>
      {failed && <p role="alert" className="text-sm text-destructive">ログインに失敗しました</p>}
    </div>
  )
}

export default LoginPage
