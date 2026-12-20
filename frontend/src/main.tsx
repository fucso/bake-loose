import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import { AuthProvider } from './lib/auth'
import { createFirebaseAuth } from './lib/firebase-auth'
import { GraphqlProvider } from './lib/GraphqlProvider'
import { router } from './routes/router'
import './index.css'

const auth = createFirebaseAuth()

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <AuthProvider auth={auth}>
      <GraphqlProvider auth={auth}>
        <RouterProvider router={router} />
      </GraphqlProvider>
    </AuthProvider>
  </StrictMode>,
)
