import { initializeApp } from 'firebase/app'
import {
  connectAuthEmulator,
  getAuth,
  GoogleAuthProvider,
  onAuthStateChanged,
  signInWithPopup,
  signOut,
} from 'firebase/auth'
import type { AuthClient } from './auth'
import { readFirebaseConfig } from './firebase-config'

const POPUP_DISMISSED_CODES = ['auth/popup-closed-by-user', 'auth/cancelled-popup-request']

const createFirebaseAuthClient = (): AuthClient => {
  const config = readFirebaseConfig(import.meta.env)
  const auth = getAuth(initializeApp(config.options))
  if (config.authEmulatorHost) {
    connectAuthEmulator(auth, `http://${config.authEmulatorHost}`, { disableWarnings: true })
  }

  return {
    onUserChange: (listener) =>
      onAuthStateChanged(auth, (user) =>
        listener(user && { uid: user.uid, getIdToken: () => user.getIdToken() }),
      ),
    signInWithGoogle: async () => {
      try {
        await signInWithPopup(auth, new GoogleAuthProvider())
      } catch (error) {
        const code = (error as { code?: string }).code
        if (code && POPUP_DISMISSED_CODES.includes(code)) {
          return
        }
        throw error
      }
    },
    signOut: () => signOut(auth),
  }
}

export const firebaseAuthClient = createFirebaseAuthClient()
