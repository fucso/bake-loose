import { useMemo, useState, type ReactNode } from 'react'
import { AuthContext, type AuthContextValue, type AuthState } from '../../src/lib/auth-context'

type FakeAuthProviderProps = {
  initialStatus?: AuthState['status']
  onSignIn?: () => void
  onSignOut?: () => void
  children: ReactNode
}

export const FakeAuthProvider = ({
  initialStatus = 'signedOut',
  onSignIn,
  onSignOut,
  children,
}: FakeAuthProviderProps) => {
  const [status, setStatus] = useState(initialStatus)

  const value = useMemo<AuthContextValue>(
    () => ({
      status,
      signIn: async () => {
        onSignIn?.()
        setStatus('signedIn')
      },
      signOut: async () => {
        onSignOut?.()
        setStatus('signedOut')
      },
    }),
    [status, onSignIn, onSignOut],
  )

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}
