import { UserRound } from 'lucide-react'
import { useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { Button } from '@/components/ui/button'
import { useAuth } from '@/lib/auth-context'

const AccountMenu = () => {
  const { signOut } = useAuth()
  const navigate = useNavigate()
  const [open, setOpen] = useState(false)

  const handleLogout = async () => {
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
        aria-controls="account-menu"
        onClick={() => setOpen((v) => !v)}
      >
        <UserRound />
      </Button>
      {open && (
        <div
          id="account-menu"
          className="absolute right-0 z-10 mt-1 rounded-lg border bg-background p-1 shadow-md"
        >
          <Button variant="ghost" onClick={handleLogout}>
            ログアウト
          </Button>
        </div>
      )}
    </div>
  )
}

export default AccountMenu
