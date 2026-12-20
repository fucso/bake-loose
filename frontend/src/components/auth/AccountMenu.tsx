import { UserRound } from 'lucide-react'
import { useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { Button } from '@/components/ui/button'
import { useAuth } from '@/lib/auth'

const AccountMenu = () => {
  const { signOut } = useAuth()
  const navigate = useNavigate()
  const [open, setOpen] = useState(false)

  const handleLogout = async () => {
    await signOut()
    // replace で履歴を置き換え、戻るボタンでログイン前の画面に戻れないようにする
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
