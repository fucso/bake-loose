import { fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { ShareLinkButton } from './ShareLinkButton'

const TRIAL_ID = '11111111-1111-4111-8111-111111111111'
const EXPECTED_URL = `${window.location.origin}/shared/${TRIAL_ID}`

const stubNavigator = (props: { clipboard?: unknown; share?: unknown }) => {
  Object.defineProperty(navigator, 'clipboard', { value: props.clipboard, configurable: true })
  Object.defineProperty(navigator, 'share', { value: props.share, configurable: true })
}

afterEach(() => stubNavigator({}))

describe('ShareLinkButton', () => {
  it('共有リンク（Trial の ID を使った URL）をクリップボードにコピーする', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    stubNavigator({ clipboard: { writeText } })
    render(<ShareLinkButton trialId={TRIAL_ID} />)

    fireEvent.click(screen.getByRole('button', { name: '共有リンクをコピー' }))

    expect(await screen.findByText('共有リンクをコピーしました')).toBeInTheDocument()
    expect(writeText).toHaveBeenCalledWith(EXPECTED_URL)
  })

  it('navigator.clipboard が無い環境では、copy コマンドで URL をコピーする', async () => {
    stubNavigator({})
    let copied = ''
    const execCommand = vi.fn((command: string) => {
      copied = (document.activeElement as HTMLTextAreaElement).value
      return command === 'copy'
    })
    Object.defineProperty(document, 'execCommand', { value: execCommand, configurable: true })
    render(<ShareLinkButton trialId={TRIAL_ID} />)

    fireEvent.click(screen.getByRole('button', { name: '共有リンクをコピー' }))

    expect(await screen.findByText('共有リンクをコピーしました')).toBeInTheDocument()
    expect(copied).toBe(EXPECTED_URL)
    expect(document.querySelector('textarea')).toBeNull()
  })

  it('コピーに失敗したら知らせる', async () => {
    stubNavigator({ clipboard: { writeText: vi.fn().mockRejectedValue(new Error('denied')) } })
    render(<ShareLinkButton trialId={TRIAL_ID} />)

    fireEvent.click(screen.getByRole('button', { name: '共有リンクをコピー' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('コピーに失敗しました')
  })

  it('端末の共有機能が使えないときは、共有のボタンを出さない', () => {
    render(<ShareLinkButton trialId={TRIAL_ID} />)
    expect(screen.queryByRole('button', { name: '共有する' })).not.toBeInTheDocument()
  })

  it('端末の共有機能が使えるときは、共有シートに URL を渡す', async () => {
    const share = vi.fn().mockResolvedValue(undefined)
    stubNavigator({ share })
    render(<ShareLinkButton trialId={TRIAL_ID} />)

    fireEvent.click(screen.getByRole('button', { name: '共有する' }))

    await vi.waitFor(() => expect(share).toHaveBeenCalledWith({ url: EXPECTED_URL }))
  })

  it('共有シートを閉じただけなら、失敗として扱わない', async () => {
    const share = vi.fn().mockRejectedValue(new DOMException('cancel', 'AbortError'))
    stubNavigator({ share })
    render(<ShareLinkButton trialId={TRIAL_ID} />)

    fireEvent.click(screen.getByRole('button', { name: '共有する' }))

    await vi.waitFor(() => expect(share).toHaveBeenCalled())
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })
})
