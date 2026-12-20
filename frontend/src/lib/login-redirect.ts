type LocationLike = { pathname: string; search: string; hash: string }

export type LoginState = { from: string }

export const toLoginState = ({ pathname, search, hash }: LocationLike): LoginState => ({
  from: `${pathname}${search}${hash}`,
})

const isInAppPath = (path: string) => path.startsWith('/') && !path.startsWith('//')

export const parseRedirectTarget = (state: unknown): string => {
  const from = (state as Partial<LoginState> | null)?.from
  if (typeof from === 'string' && isInAppPath(from)) {
    return from
  }
  return '/'
}
