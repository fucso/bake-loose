import { useState } from "react"
import { Navigate, useLocation } from "react-router-dom"

import { Button } from "@/components/ui/button"
import { useAuthClient, useAuthState } from "@/lib/auth"
import { parseRedirectTarget } from "@/lib/login-redirect"
import { useSingleFlight } from "@/lib/use-single-flight"

const LoginPage = () => {
  const auth = useAuthClient()
  const state = useAuthState()
  const location = useLocation()
  const [signingIn, setSigningIn] = useState(false)
  const [errorMessage, setErrorMessage] = useState<string | null>(null)
  const singleFlight = useSingleFlight()

  if (state.status === "signedIn") {
    return <Navigate to={parseRedirectTarget(location.state)} replace />
  }

  const handleSignIn = () =>
    singleFlight(async () => {
      setErrorMessage(null)
      setSigningIn(true)
      try {
        await auth.signInWithGoogle()
      } catch {
        setErrorMessage("ログインに失敗しました。もう一度お試しください")
      } finally {
        setSigningIn(false)
      }
    })

  return (
    <main className="flex min-h-svh flex-col items-center justify-center gap-8 p-8 font-sans">
      <div className="flex flex-col items-center gap-3">
        <img src="/pwa-192x192.png" alt="" className="size-20 rounded-2xl" />
        <h1 className="text-2xl font-bold">bake-loose</h1>
      </div>
      <div className="flex flex-col items-center gap-3">
        <Button
          size="lg"
          disabled={state.status === "loading" || signingIn}
          onClick={handleSignIn}
        >
          Google でログイン
        </Button>
        {errorMessage && (
          <p role="alert" className="text-sm text-destructive">
            {errorMessage}
          </p>
        )}
      </div>
    </main>
  )
}

export default LoginPage
