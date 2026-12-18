import { Menu } from '@base-ui/react/menu'
import { CircleUser, LogOut } from 'lucide-react'

import { Button } from '@/components/ui/button'

type AccountMenuProps = {
  onSignOut: () => void
}

const AccountMenu = ({ onSignOut }: AccountMenuProps) => {
  return (
    <Menu.Root>
      <Menu.Trigger render={<Button variant="ghost" size="icon" aria-label="アカウント" />}>
        <CircleUser aria-hidden="true" />
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Positioner align="end" sideOffset={4}>
          <Menu.Popup className="rounded-lg border bg-popover p-1 text-popover-foreground shadow-md">
            <Menu.Item
              onClick={onSignOut}
              className="flex cursor-default items-center gap-2 rounded-md px-2.5 py-1.5 text-sm outline-none data-[highlighted]:bg-muted"
            >
              <LogOut className="size-4" aria-hidden="true" />
              ログアウト
            </Menu.Item>
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  )
}

export { AccountMenu }
