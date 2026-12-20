import { Menu } from "@base-ui/react/menu"
import { EllipsisVertical, LogOut } from "lucide-react"
import { useNavigate } from "react-router-dom"

import { buttonVariants } from "@/components/ui/button"
import { useAuthClient } from "@/lib/auth"

/** ヘッダーに置くアカウント用の折りたたみメニュー。中身はログアウトだけ */
const AccountMenu = () => {
  const auth = useAuthClient()
  const navigate = useNavigate()

  const handleSignOut = async () => {
    await auth.signOut()
    // 未ログイン時のリダイレクトと違い、ログアウトでは戻り先を持たせない
    navigate("/login", { replace: true })
  }

  return (
    <Menu.Root>
      <Menu.Trigger
        aria-label="アカウントメニュー"
        className={buttonVariants({ variant: "ghost", size: "icon" })}
      >
        <EllipsisVertical aria-hidden="true" />
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Positioner align="end" sideOffset={4} className="z-50 outline-none">
          <Menu.Popup className="min-w-36 rounded-lg border border-border bg-popover p-1 text-popover-foreground shadow-md outline-none">
            <Menu.Item
              onClick={handleSignOut}
              className="flex cursor-default items-center gap-2 rounded-md px-2 py-1.5 text-sm outline-none select-none data-highlighted:bg-muted"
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
