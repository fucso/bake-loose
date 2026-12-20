import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import { AuthContext } from './lib/auth'
import { createFirebaseAuthClient } from './lib/firebase-auth'
import { router } from './routes/router'
import './index.css'

const authClient = createFirebaseAuthClient()

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <AuthContext value={authClient}>
      <RouterProvider router={router} />
    </AuthContext>
  </StrictMode>,
)
