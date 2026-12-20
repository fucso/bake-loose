import { CircleUserRound } from 'lucide-react'
import { Menu } from '@base-ui/react/menu'
import { useNavigate } from 'react-router-dom'

import { buttonVariants } from '@/components/ui/button'
import { useAuth } from '@/lib/auth-context'
import { cn } from '@/lib/utils'

const AccountMenu = () => {
  const { signOut } = useAuth()
  const navigate = useNavigate()

  const handleSignOut = async () => {
    await signOut()
    navigate('/login', { replace: true })
  }

  return (
    <Menu.Root>
      <Menu.Trigger
        aria-label="アカウント"
        className={cn(buttonVariants({ variant: 'ghost', size: 'icon' }))}
      >
        <CircleUserRound aria-hidden="true" />
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Positioner align="end" sideOffset={4} className="z-50">
          <Menu.Popup className="min-w-32 rounded-lg border border-border bg-popover p-1 text-popover-foreground shadow-lg outline-none">
            <Menu.Item
              onClick={handleSignOut}
              className="flex cursor-default items-center rounded-md px-2 py-1.5 text-sm outline-none select-none data-[highlighted]:bg-muted"
            >
              ログアウト
            </Menu.Item>
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  )
}

export default AccountMenu
