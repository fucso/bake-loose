import { Link, Outlet } from 'react-router-dom'

import { AccountMenu } from '@/components/auth/AccountMenu'

const RootLayout = () => {
  return (
    <div className="font-sans">
      <header className="flex items-center justify-between border-b px-8 py-4">
        <Link to="/" className="text-xl font-bold">
          bake-loose
        </Link>
        <AccountMenu />
      </header>
      <main className="p-8">
        <Outlet />
      </main>
    </div>
  )
}

export default RootLayout
