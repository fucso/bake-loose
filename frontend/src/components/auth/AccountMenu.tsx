import { useState } from 'react'
import { Popover } from '@base-ui/react/popover'
import { ChevronDown } from 'lucide-react'
import { useNavigate } from 'react-router-dom'
import { Button } from '@/components/ui/button'
import { useAuth } from '@/lib/auth'

/** ヘッダーのアカウント用メニュー。中身はログアウトボタンだけで、名前やアイコンは出さない */
const AccountMenu = () => {
  const { signOut } = useAuth()
  const navigate = useNavigate()
  const [failed, setFailed] = useState(false)

  const handleSignOut = async () => {
    setFailed(false)
    try {
      await signOut()
    } catch {
      setFailed(true)
      return
    }
    // 未ログイン検知のリダイレクト（ログイン後に今の画面へ戻る）より、状態を持たない /login を優先する
    navigate('/login', { replace: true })
  }

  return (
    <Popover.Root>
      <Popover.Trigger render={<Button variant="ghost" size="sm" />}>
        アカウント
        <ChevronDown aria-hidden="true" />
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Positioner align="end" sideOffset={8} className="z-50">
          <Popover.Popup className="flex flex-col gap-2 rounded-xl border border-border bg-popover p-2 text-popover-foreground shadow-lg outline-none">
            <Button variant="ghost" size="sm" onClick={handleSignOut}>
              ログアウト
            </Button>
            {failed && (
              <p role="alert" className="px-2 text-xs text-destructive">
                ログアウトに失敗しました
              </p>
            )}
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  )
}

export { AccountMenu }
