import { useState } from 'react'
import { Popover } from '@base-ui/react/popover'
import { ChevronDown } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useAuth } from '@/lib/auth'

/**
 * ヘッダーのアカウント用メニュー。中身はログアウトボタンだけで、名前やアイコンは出さない。
 * ログアウト後の `/login` への遷移は RequireAuth が行う。
 */
const AccountMenu = () => {
  const { signOut } = useAuth()
  const [failed, setFailed] = useState(false)

  const handleSignOut = async () => {
    setFailed(false)
    try {
      await signOut()
    } catch {
      setFailed(true)
      return
    }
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
