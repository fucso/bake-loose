import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { AuthContext, type AuthClient, type AuthState } from './auth-context'
import { firebaseAuthClient } from './firebase-auth-client'

export const AuthProvider = ({
  client = firebaseAuthClient,
  children,
}: {
  client?: AuthClient
  children: ReactNode
}) => {
  const [state, setState] = useState<AuthState>({ status: 'loading' })

  useEffect(() => client.subscribe(setState), [client])

  const value = useMemo(
    () => ({ state, signIn: client.signInWithGoogle, signOut: client.signOut }),
    [state, client],
  )

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}
