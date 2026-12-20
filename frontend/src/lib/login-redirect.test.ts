import { describe, expect, it } from 'vitest'

import { parseRedirectTarget, toLoginState } from './login-redirect'

describe('login-redirect', () => {
  it('開こうとした URL をパス・クエリ・ハッシュごと戻り先にする', () => {
    const state = toLoginState({ pathname: '/projects/1', search: '?tab=trials', hash: '#top' })

    expect(parseRedirectTarget(state)).toBe('/projects/1?tab=trials#top')
  })

  it.each([
    ['state がない', null],
    ['from が文字列でない', { from: 1 }],
    ['アプリ外の絶対 URL', { from: 'https://evil.example.com' }],
    ['プロトコル相対 URL', { from: '//evil.example.com' }],
  ])('%s場合はトップに戻す', (_, state) => {
    expect(parseRedirectTarget(state)).toBe('/')
  })
})
