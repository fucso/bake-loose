import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import { AuthProvider } from './lib/auth'
import { firebaseAuthClient } from './lib/firebase'
import { router } from './routes/router'
import './index.css'

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <AuthProvider client={firebaseAuthClient}>
      <RouterProvider router={router} />
    </AuthProvider>
  </StrictMode>,
)
