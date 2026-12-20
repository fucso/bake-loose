import { initializeApp } from 'firebase/app'
import { connectAuthEmulator, getAuth, type Auth } from 'firebase/auth'

let auth: Auth | undefined

export const getFirebaseAuth = (): Auth => {
  if (auth) return auth

  const emulatorHost = import.meta.env.VITE_FIREBASE_AUTH_EMULATOR_HOST
  const app = initializeApp({
    apiKey: import.meta.env.VITE_FIREBASE_API_KEY || (emulatorHost ? 'demo-api-key' : undefined),
    authDomain: import.meta.env.VITE_FIREBASE_AUTH_DOMAIN || (emulatorHost ? 'localhost' : undefined),
    projectId: import.meta.env.VITE_FIREBASE_PROJECT_ID,
  })
  auth = getAuth(app)
  if (emulatorHost) {
    connectAuthEmulator(auth, `http://${emulatorHost}`, { disableWarnings: true })
  }
  return auth
}
