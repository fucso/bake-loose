import { Menu } from '@base-ui/react/menu'
import { useState } from 'react'
import { CircleUser, LogOut } from 'lucide-react'
import { useNavigate } from 'react-router-dom'
import { useAuth } from '@/lib/auth'

/** ヘッダーのアカウントメニュー。中身はログアウトだけ */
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
    navigate('/login', { replace: true })
  }

  return (
    <div className="flex items-center gap-2">
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          ログアウトに失敗しました
        </p>
      )}
      <Menu.Root>
        <Menu.Trigger
          aria-label="アカウント"
          className="inline-flex size-8 items-center justify-center rounded-lg hover:bg-muted"
        >
          <CircleUser className="size-5" aria-hidden="true" />
        </Menu.Trigger>
        <Menu.Portal>
          <Menu.Positioner align="end" sideOffset={4} className="z-50">
            <Menu.Popup className="rounded-lg border bg-popover p-1 text-popover-foreground shadow-md outline-none">
              <Menu.Item
                onClick={handleSignOut}
                className="flex cursor-pointer items-center gap-2 rounded-md px-3 py-2 text-sm outline-none data-[highlighted]:bg-muted"
              >
                <LogOut className="size-4" aria-hidden="true" />
                ログアウト
              </Menu.Item>
            </Menu.Popup>
          </Menu.Positioner>
        </Menu.Portal>
      </Menu.Root>
    </div>
  )
}

export default AccountMenu
