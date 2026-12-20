import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react'
import {
  GoogleAuthProvider,
  onAuthStateChanged,
  signInWithPopup,
  signOut as firebaseSignOut,
  type Auth,
} from 'firebase/auth'

export type AuthUser = { uid: string }

export type AuthClient = {
  subscribe: (listener: (user: AuthUser | null) => void) => () => void
  signInWithGoogle: () => Promise<void>
  signOut: () => Promise<void>
}

export const createFirebaseAuthClient = (auth: Auth): AuthClient => ({
  subscribe: (listener) => onAuthStateChanged(auth, listener),
  signInWithGoogle: async () => {
    await signInWithPopup(auth, new GoogleAuthProvider())
  },
  signOut: () => firebaseSignOut(auth),
})

export type AuthState =
  | { status: 'loading' }
  | { status: 'signedOut' }
  | { status: 'signedIn'; user: AuthUser }

type AuthContextValue = AuthState & Pick<AuthClient, 'signInWithGoogle' | 'signOut'>

const AuthContext = createContext<AuthContextValue | null>(null)

export const AuthProvider = ({ client, children }: { client: AuthClient; children: ReactNode }) => {
  const [state, setState] = useState<AuthState>({ status: 'loading' })

  useEffect(
    () =>
      client.subscribe((user) =>
        setState(user ? { status: 'signedIn', user } : { status: 'signedOut' }),
      ),
    [client],
  )

  const value = useMemo<AuthContextValue>(
    () => ({
      ...state,
      signInWithGoogle: client.signInWithGoogle,
      signOut: client.signOut,
    }),
    [state, client],
  )

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}

export const useAuth = () => {
  const value = useContext(AuthContext)
  if (!value) throw new Error('useAuth は AuthProvider の内側で使う')
  return value
}
