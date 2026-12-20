import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import { Provider } from 'urql'
import { AuthProvider } from './lib/auth'
import { createFirebaseAuth } from './lib/firebase-auth'
import { createGraphqlClient } from './lib/graphql-client'
import { router } from './routes/router'
import './index.css'

const auth = createFirebaseAuth()
const graphqlClient = createGraphqlClient(auth.getIdToken)

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <AuthProvider auth={auth}>
      <Provider value={graphqlClient}>
        <RouterProvider router={router} />
      </Provider>
    </AuthProvider>
  </StrictMode>,
)
