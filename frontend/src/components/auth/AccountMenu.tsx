import { useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { UserRound } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { useAuth } from '@/lib/auth'

const AccountMenu = () => {
  const [open, setOpen] = useState(false)
  const { signOut } = useAuth()
  const navigate = useNavigate()

  const handleSignOut = async () => {
    await signOut()
    navigate('/login', { replace: true })
  }

  return (
    <div className="relative">
      <Button
        variant="ghost"
        size="icon"
        aria-label="アカウント"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        <UserRound />
      </Button>
      {open && (
        <div className="absolute right-0 z-10 mt-1 rounded-lg border bg-background p-1 shadow-md">
          <Button variant="ghost" onClick={handleSignOut}>
            ログアウト
          </Button>
        </div>
      )}
    </div>
  )
}

export default AccountMenu
