/* eslint-disable react-refresh/only-export-components -- Context と hook を同居させる */
import { GoogleAuthProvider, onAuthStateChanged, signInWithPopup, signOut } from 'firebase/auth'
import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react'
import { auth } from './firebase'

export type AuthState = { status: 'loading' } | { status: 'signedOut' } | { status: 'signedIn' }

/** 認証バックエンド（Firebase）の差し替え口。テストでは偽物を注入する */
export type AuthClient = {
  subscribe: (listener: (state: AuthState) => void) => () => void
  signInWithGoogle: () => Promise<void>
  signOut: () => Promise<void>
}

export const firebaseAuthClient: AuthClient = {
  subscribe: (listener) =>
    onAuthStateChanged(auth, (user) => listener({ status: user ? 'signedIn' : 'signedOut' })),
  signInWithGoogle: async () => {
    await signInWithPopup(auth, new GoogleAuthProvider())
  },
  signOut: () => signOut(auth),
}

type AuthContextValue = {
  state: AuthState
  signIn: () => Promise<void>
  signOut: () => Promise<void>
}

const AuthContext = createContext<AuthContextValue | null>(null)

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

export const useAuth = (): AuthContextValue => {
  const value = useContext(AuthContext)
  if (!value) throw new Error('useAuth は AuthProvider の内側で使用してください')
  return value
}
