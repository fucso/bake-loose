import { render, screen } from '@testing-library/react'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'
import { describe, expect, it, vi } from 'vitest'
import { createFakeAuthClient } from '../../test/mocks/auth'
import { AuthProvider } from '@/lib/auth'
import { routes } from './router'

vi.mock('@/lib/firebase', () => ({ firebaseAuth: { currentUser: null } }))

describe('routes', () => {
  it('未ログインで存在しない URL を開くと /login に移る', async () => {
    const router = createMemoryRouter(routes, { initialEntries: ['/no-such-page?x=1'] })

    render(
      <AuthProvider client={createFakeAuthClient()}>
        <RouterProvider router={router} />
      </AuthProvider>,
    )

    expect(await screen.findByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
    expect(router.state.location.pathname).toBe('/login')
  })
})
