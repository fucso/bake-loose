import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'

import { AccountMenu } from './AccountMenu'

describe('AccountMenu', () => {
  it('閉じているときはログアウトを表示しない', () => {
    render(<AccountMenu onSignOut={vi.fn()} />)
    expect(screen.queryByRole('menuitem', { name: 'ログアウト' })).not.toBeInTheDocument()
  })

  it('開いてログアウトを選ぶと onSignOut が呼ばれる', async () => {
    const onSignOut = vi.fn()
    render(<AccountMenu onSignOut={onSignOut} />)

    await userEvent.click(screen.getByRole('button', { name: 'アカウント' }))
    await userEvent.click(await screen.findByRole('menuitem', { name: 'ログアウト' }))

    expect(onSignOut).toHaveBeenCalledOnce()
  })
})
