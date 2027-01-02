import { fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { ShareLinkButton } from './ShareLinkButton'

const TRIAL_ID = '11111111-1111-4111-8111-111111111111'
const EXPECTED_URL = `${window.location.origin}/shared/${TRIAL_ID}`

const stubClipboard = (clipboard: unknown) => {
  Object.defineProperty(navigator, 'clipboard', { value: clipboard, configurable: true })
}

afterEach(() => stubClipboard(undefined))

describe('ShareLinkButton', () => {
  it('公開リンク（Trial の ID を使った URL）をクリップボードにコピーする', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    stubClipboard({ writeText })
    render(<ShareLinkButton trialId={TRIAL_ID} />)

    fireEvent.click(screen.getByRole('button', { name: '公開リンクをコピー' }))

    expect(await screen.findByText('コピーしました')).toBeInTheDocument()
    expect(writeText).toHaveBeenCalledWith(EXPECTED_URL)
  })

  it('navigator.clipboard が無い環境では、copy コマンドで URL をコピーする', async () => {
    stubClipboard(undefined)
    let copied = ''
    const execCommand = vi.fn((command: string) => {
      copied = (document.activeElement as HTMLTextAreaElement).value
      return command === 'copy'
    })
    Object.defineProperty(document, 'execCommand', { value: execCommand, configurable: true })
    render(<ShareLinkButton trialId={TRIAL_ID} />)

    fireEvent.click(screen.getByRole('button', { name: '公開リンクをコピー' }))

    expect(await screen.findByText('コピーしました')).toBeInTheDocument()
    expect(copied).toBe(EXPECTED_URL)
    expect(document.querySelector('textarea')).toBeNull()
  })

  it('コピーに失敗したら知らせる', async () => {
    stubClipboard({ writeText: vi.fn().mockRejectedValue(new Error('denied')) })
    render(<ShareLinkButton trialId={TRIAL_ID} />)

    fireEvent.click(screen.getByRole('button', { name: '公開リンクをコピー' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('コピーに失敗しました')
  })
})
