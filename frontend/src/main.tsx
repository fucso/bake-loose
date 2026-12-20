import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import { AuthProvider } from './lib/auth'
import { firebaseAuth } from './lib/firebase'
import GraphqlProvider from './components/auth/GraphqlProvider'
import { createAppGraphqlClient } from './lib/graphql-client'
import { router } from './routes/router'
import './index.css'

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <AuthProvider auth={firebaseAuth}>
      <GraphqlProvider createClient={createAppGraphqlClient}>
        <RouterProvider router={router} />
      </GraphqlProvider>
    </AuthProvider>
  </StrictMode>,
)
