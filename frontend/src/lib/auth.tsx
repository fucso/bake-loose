import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { GoogleAuthProvider, onAuthStateChanged, signInWithPopup, type Auth } from 'firebase/auth'
import { AuthContext, type AuthContextValue, type AuthState } from './auth-context'
import { getFirebaseAuth } from './firebase'

const POPUP_CANCELLED_CODES = ['auth/popup-closed-by-user', 'auth/cancelled-popup-request']

const isPopupCancelled = (error: unknown) =>
  typeof error === 'object' &&
  error !== null &&
  'code' in error &&
  POPUP_CANCELLED_CODES.includes(String(error.code))

type AuthProviderProps = {
  auth?: Auth
  children: ReactNode
}

export const AuthProvider = ({ auth = getFirebaseAuth(), children }: AuthProviderProps) => {
  const [state, setState] = useState<AuthState>({ status: 'loading' })

  useEffect(
    () =>
      onAuthStateChanged(auth, (user) => setState({ status: user ? 'signedIn' : 'signedOut' })),
    [auth],
  )

  const value = useMemo<AuthContextValue>(
    () => ({
      ...state,
      signIn: async () => {
        try {
          await signInWithPopup(auth, new GoogleAuthProvider())
        } catch (error) {
          if (!isPopupCancelled(error)) throw error
        }
      },
      signOut: () => auth.signOut(),
    }),
    [auth, state],
  )

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}
