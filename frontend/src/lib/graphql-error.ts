import type { CombinedError } from "urql"

// GraphQL エラーはバックエンドでユーザー向けに変換済みのためそのまま返す。無ければ（ネットワークエラー等）fallbackMessage
const toUserFacingErrorMessage = (
  error: CombinedError | undefined,
  fallbackMessage: string
): string | null => {
  if (!error) {
    return null
  }
  return error.graphQLErrors[0]?.message ?? fallbackMessage
}

export { toUserFacingErrorMessage }
