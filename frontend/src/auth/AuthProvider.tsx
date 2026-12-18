import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { GoogleAuthProvider, onAuthStateChanged, signInWithPopup, signOut } from 'firebase/auth'

import { auth } from '@/lib/firebase'
import { AuthContext, type AuthState } from './auth-context'

const AuthProvider = ({ children }: { children: ReactNode }) => {
  const [session, setSession] = useState<{ loading: boolean; uid: string | null }>({
    loading: true,
    uid: null,
  })

  useEffect(
    () => onAuthStateChanged(auth, (user) => setSession({ loading: false, uid: user?.uid ?? null })),
    [],
  )

  const value = useMemo<AuthState>(
    () => ({
      ...session,
      signIn: async () => {
        await signInWithPopup(auth, new GoogleAuthProvider())
      },
      signOut: () => signOut(auth),
    }),
    [session],
  )

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}

export { AuthProvider }
