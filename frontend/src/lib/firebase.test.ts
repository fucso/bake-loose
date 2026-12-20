import { describe, expect, it, vi } from 'vitest'

vi.mock('firebase/app', () => ({ initializeApp: vi.fn() }))
vi.mock('firebase/auth', () => ({ connectAuthEmulator: vi.fn(), getAuth: vi.fn() }))

import { buildFirebaseConfig } from './firebase'

describe('buildFirebaseConfig', () => {
  it('authDomain 未設定なら project ID から補い、ポップアップログインに必要な値を空にしない', () => {
    const config = buildFirebaseConfig({ VITE_FIREBASE_PROJECT_ID: 'demo-bake-loose' })

    expect(config.authDomain).toBe('demo-bake-loose.firebaseapp.com')
  })

  it('authDomain が設定されていればそれを使う', () => {
    const config = buildFirebaseConfig({
      VITE_FIREBASE_PROJECT_ID: 'demo-bake-loose',
      VITE_FIREBASE_AUTH_DOMAIN: 'auth.example.com',
    })

    expect(config.authDomain).toBe('auth.example.com')
  })

  it('API キー未設定ならエミュレーター用の値を使う', () => {
    expect(buildFirebaseConfig({ VITE_FIREBASE_PROJECT_ID: 'demo-bake-loose' }).apiKey).toBe('demo-api-key')
  })
})
