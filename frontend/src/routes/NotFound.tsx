import { useLocation, type ErrorResponse } from 'react-router-dom'

/**
 * どのルートにもマッチしない URL を RequireAuth の内側で受ける。
 * 未ログインなら RequireAuth が /login へ移すので、ここに来るのはログイン済みのときだけ。
 * 表示は React Router が未マッチの URL に出す既定の 404 と同じにするため、同じ形のエラーを投げる。
 */
const NotFound = () => {
  const { pathname } = useLocation()
  throw {
    status: 404,
    statusText: 'Not Found',
    internal: true,
    data: `Error: No route matches URL "${pathname}"`,
  } satisfies ErrorResponse & { internal: boolean }
}

export default NotFound
