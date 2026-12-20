import { createContext, useContext } from 'react'

import type { AuthService } from './auth-service'

export type AuthState =
  | { status: 'loading' }
  | { status: 'signedOut' }
  | { status: 'signedIn'; uid: string }

export type AuthContextValue = {
  state: AuthState
  signInWithGoogle: AuthService['signInWithGoogle']
  signOut: AuthService['signOut']
  getIdToken: AuthService['getIdToken']
}

export const AuthContext = createContext<AuthContextValue | null>(null)

export const useAuth = (): AuthContextValue => {
  const value = useContext(AuthContext)
  if (!value) {
    throw new Error('useAuth は AuthProvider の内側で使う必要があります')
  }
  return value
}
