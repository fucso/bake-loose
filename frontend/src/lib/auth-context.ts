import { createContext, useContext } from 'react'

export type AuthState = { status: 'loading' } | { status: 'signedOut' } | { status: 'signedIn' }

export type AuthContextValue = AuthState & {
  signIn: () => Promise<void>
  signOut: () => Promise<void>
}

export const AuthContext = createContext<AuthContextValue | null>(null)

export const useAuth = (): AuthContextValue => {
  const value = useContext(AuthContext)
  if (!value) throw new Error('useAuth は AuthProvider の内側で使う必要があります')
  return value
}
