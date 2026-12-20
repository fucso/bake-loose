import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react'
import {
  GoogleAuthProvider,
  onAuthStateChanged,
  signInWithPopup,
  signOut,
  type Auth,
} from 'firebase/auth'

export type AuthState = 'loading' | 'signedIn' | 'signedOut'

type AuthContextValue = {
  state: AuthState
  signIn: () => Promise<void>
  signOut: () => Promise<void>
}

const AuthContext = createContext<AuthContextValue | null>(null)

export const AuthProvider = ({ auth, children }: { auth: Auth; children: ReactNode }) => {
  const [state, setState] = useState<AuthState>('loading')

  useEffect(
    () => onAuthStateChanged(auth, (user) => setState(user ? 'signedIn' : 'signedOut')),
    [auth],
  )

  const value = useMemo<AuthContextValue>(
    () => ({
      state,
      signIn: async () => {
        await signInWithPopup(auth, new GoogleAuthProvider())
      },
      signOut: () => signOut(auth),
    }),
    [auth, state],
  )

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}

/** テストと Storybook が状態を固定して差し込むための Provider */
export const StaticAuthProvider = ({
  value,
  children,
}: {
  value: AuthContextValue
  children: ReactNode
}) => <AuthContext.Provider value={value}>{children}</AuthContext.Provider>

// eslint-disable-next-line react-refresh/only-export-components
export const useAuth = () => {
  const value = useContext(AuthContext)
  if (!value) throw new Error('useAuth は AuthProvider の内側で使う')
  return value
}
