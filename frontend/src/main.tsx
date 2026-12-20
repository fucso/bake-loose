import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import { AuthProvider, createFirebaseAuthClient } from './lib/auth'
import { firebaseAuth } from './lib/firebase'
import { GraphqlProvider } from './lib/graphql-provider'
import { router } from './routes/router'
import './index.css'

const authClient = createFirebaseAuthClient(firebaseAuth)

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <AuthProvider client={authClient}>
      <GraphqlProvider>
        <RouterProvider router={router} />
      </GraphqlProvider>
    </AuthProvider>
  </StrictMode>,
)
