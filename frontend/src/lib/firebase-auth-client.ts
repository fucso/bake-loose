import { GoogleAuthProvider, onAuthStateChanged, signInWithPopup, signOut } from 'firebase/auth'
import type { AuthClient } from './auth-context'
import { auth } from './firebase'

export const firebaseAuthClient: AuthClient = {
  subscribe: (listener) =>
    onAuthStateChanged(auth, (user) => listener({ status: user ? 'signedIn' : 'signedOut' })),
  signInWithGoogle: async () => {
    await signInWithPopup(auth, new GoogleAuthProvider())
  },
  signOut: () => signOut(auth),
}
