import { describe, expect, it } from 'vitest'
import { readFirebaseConfig } from './firebase-config'

describe('readFirebaseConfig', () => {
  it('エミュレーター指定時は API キーと project ID だけで設定を組み立て、接続先を返す', () => {
    const config = readFirebaseConfig({
      VITE_FIREBASE_API_KEY: 'demo-api-key',
      VITE_FIREBASE_PROJECT_ID: 'demo-bake-loose',
      VITE_FIREBASE_AUTH_EMULATOR_HOST: 'localhost:9099',
    })

    expect(config.authEmulatorHost).toBe('localhost:9099')
    expect(config.options).toMatchObject({
      apiKey: 'demo-api-key',
      projectId: 'demo-bake-loose',
    })
  })

  it('エミュレーター未指定時は接続先を返さず、authDomain も必須になる', () => {
    const base = {
      VITE_FIREBASE_API_KEY: 'key',
      VITE_FIREBASE_PROJECT_ID: 'bake-loose',
    }

    expect(() => readFirebaseConfig(base)).toThrow('VITE_FIREBASE_AUTH_DOMAIN')

    const config = readFirebaseConfig({
      ...base,
      VITE_FIREBASE_AUTH_DOMAIN: 'bake-loose.firebaseapp.com',
    })
    expect(config.authEmulatorHost).toBeUndefined()
    expect(config.options.authDomain).toBe('bake-loose.firebaseapp.com')
  })

  it('未設定の変数名をすべてエラーメッセージに含める', () => {
    expect(() => readFirebaseConfig({})).toThrow(
      'VITE_FIREBASE_API_KEY, VITE_FIREBASE_AUTH_DOMAIN, VITE_FIREBASE_PROJECT_ID',
    )
  })
})
