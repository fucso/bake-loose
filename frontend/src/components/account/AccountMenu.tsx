import { useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { Menu } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useAuth } from '@/lib/auth'

const AccountMenu = () => {
  const { signOut } = useAuth()
  const navigate = useNavigate()
  const [open, setOpen] = useState(false)

  const handleSignOut = async () => {
    await signOut()
    navigate('/login', { replace: true })
  }

  return (
    <div className="relative">
      <Button
        variant="ghost"
        size="icon"
        aria-label="アカウントメニュー"
        aria-expanded={open}
        onClick={() => setOpen((prev) => !prev)}
      >
        <Menu aria-hidden="true" />
      </Button>
      {open && (
        <div className="absolute right-0 z-10 mt-1 rounded-md border bg-background p-1 shadow-md">
          <Button variant="ghost" size="sm" onClick={handleSignOut}>
            ログアウト
          </Button>
        </div>
      )}
    </div>
  )
}

export default AccountMenu
