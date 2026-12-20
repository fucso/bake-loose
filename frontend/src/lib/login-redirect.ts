type LocationLike = { pathname: string; search: string; hash: string }

/** `/login` への遷移に添える state。ログイン後に戻る先の URL を持つ */
export type LoginState = { from: string }

export const toLoginState = ({ pathname, search, hash }: LocationLike): LoginState => ({
  from: `${pathname}${search}${hash}`,
})

/**
 * `/login` の location.state からログイン後に戻る先を取り出す。
 * state は履歴に残る任意の値なので、アプリ内のパス以外は既定の `/` に倒す。
 */
export const parseRedirectTarget = (state: unknown): string => {
  const from = (state as Partial<LoginState> | null)?.from
  if (typeof from === 'string' && from.startsWith('/') && !from.startsWith('//')) {
    return from
  }
  return '/'
}
