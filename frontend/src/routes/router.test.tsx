import { render, screen, waitFor } from '@testing-library/react'
import { createMemoryRouter, RouterProvider } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import { createFakeAuthClient } from '../../test/mocks/auth'
import { AuthProvider } from '../lib/auth'
import { router } from './router'

describe('router', () => {
  it('未ログインで存在しない URL を開いても /login に移る', async () => {
    const { client } = createFakeAuthClient({ status: 'signedOut' })
    const memory = createMemoryRouter(router.routes, { initialEntries: ['/no-such-page/1'] })
    render(
      <AuthProvider client={client}>
        <RouterProvider router={memory} />
      </AuthProvider>,
    )

    await waitFor(() => expect(memory.state.location.pathname).toBe('/login'))
    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
  })
})
