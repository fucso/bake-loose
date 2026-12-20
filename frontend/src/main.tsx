import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import { AuthProvider } from './components/auth/AuthProvider'
import { GraphqlProvider } from './components/auth/GraphqlProvider'
import { firebaseAuthService } from './lib/firebase-auth'
import { router } from './routes/router'
import './index.css'

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <AuthProvider service={firebaseAuthService}>
      <GraphqlProvider>
        <RouterProvider router={router} />
      </GraphqlProvider>
    </AuthProvider>
  </StrictMode>,
)
