import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { GoogleAuthProvider, onAuthStateChanged, signInWithPopup, signOut } from 'firebase/auth'

import { auth } from '@/lib/firebase'
import { AuthContext, type AuthState } from './auth-context'

const AuthProvider = ({ children }: { children: ReactNode }) => {
  const [session, setSession] = useState({
    loading: true,
    uid: null as string | null,
    signedOutByUser: false,
  })
  const signingOut = useRef(false)

  useEffect(
    () =>
      onAuthStateChanged(auth, (user) => {
        setSession({
          loading: false,
          uid: user?.uid ?? null,
          signedOutByUser: !user && signingOut.current,
        })
        signingOut.current = false
      }),
    [],
  )

  const value = useMemo<AuthState>(
    () => ({
      ...session,
      signIn: async () => {
        await signInWithPopup(auth, new GoogleAuthProvider())
      },
      signOut: () => {
        signingOut.current = true
        return signOut(auth)
      },
    }),
    [session],
  )

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}

export { AuthProvider }
