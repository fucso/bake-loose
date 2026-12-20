import { useEffect, useMemo, useState, type ReactNode } from 'react'

import { AuthContext, type AuthState } from '@/lib/auth-context'
import type { AuthService } from '@/lib/auth-service'

type AuthProviderProps = {
  service: AuthService
  children: ReactNode
}

const AuthProvider = ({ service, children }: AuthProviderProps) => {
  const [state, setState] = useState<AuthState>({ status: 'loading' })

  useEffect(
    () =>
      service.subscribe((user) =>
        setState(user ? { status: 'signedIn', uid: user.uid } : { status: 'signedOut' }),
      ),
    [service],
  )

  const value = useMemo(
    () => ({
      state,
      signInWithGoogle: service.signInWithGoogle,
      signOut: service.signOut,
      getIdToken: service.getIdToken,
    }),
    [state, service],
  )

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}

export { AuthProvider }
