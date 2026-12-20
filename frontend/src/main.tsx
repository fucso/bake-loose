import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import { Provider } from 'urql'
import { AuthProvider, createFirebaseAuthClient } from './lib/auth'
import { firebaseAuth } from './lib/firebase'
import { graphqlClient } from './lib/graphql-client'
import { router } from './routes/router'
import './index.css'

const authClient = createFirebaseAuthClient(firebaseAuth)

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <AuthProvider client={authClient}>
      <Provider value={graphqlClient}>
        <RouterProvider router={router} />
      </Provider>
    </AuthProvider>
  </StrictMode>,
)
