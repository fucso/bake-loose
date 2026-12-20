import { createContext, useContext } from 'react'

export type AuthState = { status: 'loading' } | { status: 'signedOut' } | { status: 'signedIn' }

export type AuthClient = {
  subscribe: (listener: (state: AuthState) => void) => () => void
  signInWithGoogle: () => Promise<void>
  signOut: () => Promise<void>
}

export type AuthContextValue = {
  state: AuthState
  signIn: () => Promise<void>
  signOut: () => Promise<void>
}

export const AuthContext = createContext<AuthContextValue | null>(null)

export const useAuth = (): AuthContextValue => {
  const value = useContext(AuthContext)
  if (!value) throw new Error('useAuth は AuthProvider の内側で使用してください')
  return value
}
