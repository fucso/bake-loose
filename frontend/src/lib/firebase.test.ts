import { afterEach, describe, expect, it, vi } from 'vitest'

describe('getFirebaseAuth', () => {
  afterEach(() => {
    vi.unstubAllEnvs()
    vi.resetModules()
  })

  it('エミュレーター接続時は authDomain と apiKey を設定せずにポップアップ認証が使える設定になる', async () => {
    vi.stubEnv('VITE_FIREBASE_AUTH_EMULATOR_HOST', 'localhost:9099')
    vi.stubEnv('VITE_FIREBASE_PROJECT_ID', 'demo-bake-loose')
    const { getFirebaseAuth } = await import('./firebase')

    const auth = getFirebaseAuth()

    expect(auth.config.authDomain).toBeTruthy()
    expect(auth.config.apiKey).toBeTruthy()
    expect(auth.emulatorConfig?.host).toBe('localhost')
  })
})
