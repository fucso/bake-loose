import { useState } from 'react'
import { Navigate, useLocation } from 'react-router-dom'

import { useAuth } from '@/auth/auth-context'
import { Button } from '@/components/ui/button'
import { LoadingSpinner } from '@/components/ui-states/LoadingSpinner'
import { ErrorState } from '@/components/ui-states/ErrorState'

type LocationState = { from?: { pathname: string; search?: string; hash?: string } } | null

const LoginPage = () => {
  const { loading, uid, signIn } = useAuth()
  const location = useLocation()
  const [error, setError] = useState<string | null>(null)

  const from = (location.state as LocationState)?.from
  const destination = from ? `${from.pathname}${from.search ?? ''}${from.hash ?? ''}` : '/projects'

  if (loading) return <LoadingSpinner />
  if (uid) return <Navigate to={destination} replace />

  const handleSignIn = async () => {
    setError(null)
    try {
      await signIn()
    } catch {
      setError('ログインに失敗しました')
    }
  }

  return (
    <main className="flex min-h-screen flex-col items-center justify-center gap-8 p-8 font-sans">
      <h1 className="text-2xl font-bold">bake-loose</h1>
      <Button size="lg" onClick={handleSignIn}>
        Google でログイン
      </Button>
      {error && <ErrorState message={error} className="py-0" />}
    </main>
  )
}

export default LoginPage
