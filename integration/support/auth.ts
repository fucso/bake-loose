// ログインの手順は pr-screencast と共有する
import { installLogin, signIn } from "../../.claude/skills/pr-screencast/scripts/emulator-auth.mjs"

// 1 回の実行で同じユーザーとして動くよう、ログインは最初の 1 回だけ行う
let session: Promise<Awaited<ReturnType<typeof signIn>>> | undefined
export const emulatorSession = () => (session ??= signIn())

export { installLogin }
