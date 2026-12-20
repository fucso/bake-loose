import { createBrowserRouter, Navigate } from 'react-router-dom'
import RequireAuth from '../components/auth/RequireAuth'
import RootLayout from '../layouts/RootLayout'
import LoginPage from '../pages/LoginPage'
import ProjectsPage from '../pages/ProjectsPage'
import ProjectDetailPage from '../pages/ProjectDetailPage'
import TrialDetailPage from '../pages/TrialDetailPage'

export const router = createBrowserRouter([
  { path: '/login', element: <LoginPage /> },
  {
    element: <RequireAuth />,
    children: [
      {
        path: '/',
        element: <RootLayout />,
        children: [
          { index: true, element: <Navigate to="/projects" replace /> },
          { path: 'projects', element: <ProjectsPage /> },
          { path: 'projects/:id', element: <ProjectDetailPage /> },
          { path: 'projects/:id/trials/:trialId', element: <TrialDetailPage /> },
          { path: '*', element: <Navigate to="/projects" replace /> },
        ],
      },
    ],
  },
])
