import { initializeApp } from 'firebase/app'
import { connectAuthEmulator, getAuth } from 'firebase/auth'

const emulatorHost = import.meta.env.VITE_FIREBASE_AUTH_EMULATOR_HOST

const app = initializeApp({
  apiKey: import.meta.env.VITE_FIREBASE_API_KEY || (emulatorHost ? 'demo-api-key' : undefined),
  authDomain: import.meta.env.VITE_FIREBASE_AUTH_DOMAIN,
  projectId: import.meta.env.VITE_FIREBASE_PROJECT_ID,
})

export const firebaseAuth = getAuth(app)

if (emulatorHost) {
  connectAuthEmulator(firebaseAuth, `http://${emulatorHost}`, { disableWarnings: true })
}
