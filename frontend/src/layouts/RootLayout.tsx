import { Link, Outlet, useNavigate } from 'react-router-dom'

import { useAuth } from '@/auth/auth-context'
import { AccountMenu } from '@/components/AccountMenu'

const RootLayout = () => {
  const { signOut } = useAuth()
  const navigate = useNavigate()

  const handleSignOut = async () => {
    await signOut()
    navigate('/login', { replace: true })
  }

  return (
    <div className="font-sans">
      <header className="flex items-center justify-between border-b px-8 py-4">
        <Link to="/" className="text-xl font-bold">
          bake-loose
        </Link>
        <AccountMenu onSignOut={handleSignOut} />
      </header>
      <main className="p-8">
        <Outlet />
      </main>
    </div>
  )
}

export default RootLayout
