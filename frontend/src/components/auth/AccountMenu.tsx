import { Menu } from '@base-ui/react/menu'
import { UserRound } from 'lucide-react'
import { useNavigate } from 'react-router-dom'

import { buttonVariants } from '@/components/ui/button'
import { useAuth } from '@/lib/auth-context'
import { cn } from '@/lib/utils'

/** ヘッダーのアカウントメニュー。中身はログアウトだけ */
const AccountMenu = () => {
  const { signOut } = useAuth()
  const navigate = useNavigate()

  const handleLogout = async () => {
    await signOut()
    // 未ログインでの RequireAuth の自動遷移（戻り先つき）より、戻り先なしの /login を優先する
    navigate('/login', { replace: true })
  }

  return (
    <Menu.Root>
      <Menu.Trigger
        aria-label="アカウント"
        className={cn(buttonVariants({ variant: 'ghost', size: 'icon' }))}
      >
        <UserRound aria-hidden="true" />
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Positioner align="end" sideOffset={4}>
          <Menu.Popup className="min-w-32 rounded-lg border bg-popover p-1 text-popover-foreground shadow-md outline-none">
            <Menu.Item
              onClick={handleLogout}
              className="cursor-default rounded-md px-2 py-1.5 text-sm outline-none select-none data-[highlighted]:bg-muted"
            >
              ログアウト
            </Menu.Item>
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  )
}

export { AccountMenu }
