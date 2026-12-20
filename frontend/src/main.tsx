import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import { AuthProvider } from './lib/auth'
import { GraphqlProvider } from './lib/graphql-provider'
import { router } from './routes/router'
import './index.css'

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <AuthProvider>
      <GraphqlProvider>
        <RouterProvider router={router} />
      </GraphqlProvider>
    </AuthProvider>
  </StrictMode>,
)
