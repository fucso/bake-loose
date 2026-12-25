import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { Client, CombinedError, Provider, type Exchange, type Operation, type OperationResult } from 'urql'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { filter, make, mergeMap, pipe } from 'wonka'

import { ImageGallery } from './ImageGallery'
import { resizeToJpeg, UnsupportedImageError } from '@/lib/image-resize'
import type { Image, ImageTarget } from '@/lib/trial'

// jsdom には canvas の描画が無いため、縮小は差し替える
vi.mock('@/lib/image-resize', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/lib/image-resize')>()),
  resizeToJpeg: vi.fn(),
}))

type Sent = {
  operation: Operation
  succeed: (data: unknown) => Promise<void>
  fail: (message: string) => Promise<void>
}

// 送られた mutation をテストから 1 つずつ解決する
const createManualClient = () => {
  const sent: Sent[] = []
  const exchange: Exchange = () => (ops$) =>
    pipe(
      ops$,
      filter((operation) => operation.kind !== 'teardown'),
      mergeMap((operation) =>
        make<OperationResult>((observer) => {
          const respond = (data: unknown, error?: CombinedError) =>
            act(async () => {
              observer.next({ operation, data, error, stale: false, hasNext: false })
            })
          sent.push({
            operation,
            succeed: (data) => respond(data),
            fail: (message) => respond(undefined, new CombinedError({ graphQLErrors: [message] })),
          })
          return () => {}
        }),
      ),
    )
  return { client: new Client({ url: 'http://mock.test/graphql', exchanges: [exchange] }), sent }
}

const image = (n: number): Image => ({ id: `image-${n}`, url: `https://storage.test/${n}?sig=1` })
const images = (count: number) => Array.from({ length: count }, (_, i) => image(i + 1))
const file = (name: string) => new File([name], name, { type: 'image/jpeg' })
const TARGET: ImageTarget = { kind: 'trial', trialId: 'trial-1' }

const renderGallery = (initial: Image[] = [], target: ImageTarget = TARGET) => {
  const { client, sent } = createManualClient()
  const onChanged = vi.fn()
  const onUrlExpired = vi.fn()
  const view = (list: Image[]) => (
    <Provider value={client}>
      <ImageGallery target={target} images={list} onChanged={onChanged} onUrlExpired={onUrlExpired} />
    </Provider>
  )
  const utils = render(view(initial))
  return { sent, onChanged, onUrlExpired, list: (next: Image[]) => utils.rerender(view(next)) }
}

const select = (...names: string[]) =>
  fireEvent.change(screen.getByLabelText('選んだ画像'), { target: { files: names.map(file) } })

const thumbnails = () => screen.queryAllByRole('img').map((img) => img.getAttribute('src'))

const sentName = (sent: Sent) => (sent.operation.variables as { image: File }).image.name

describe('ImageGallery', () => {
  beforeEach(() => {
    vi.mocked(resizeToJpeg).mockReset()
    vi.mocked(resizeToJpeg).mockImplementation(async (source) => source)
  })

  it('撮影と保存済みの写真の両方の入口がある', () => {
    renderGallery()

    expect(screen.getByRole('button', { name: '撮影する' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: '写真を選ぶ' })).toBeInTheDocument()
    expect(screen.getByLabelText('撮影した画像')).toHaveAttribute('capture', 'environment')
    expect(screen.getByLabelText('選んだ画像')).toHaveAttribute('multiple')
  })

  it('選んだ順に 1 枚ずつ送り、送信中と送信待ちを示す', async () => {
    const { sent, onChanged } = renderGallery()

    select('a.jpg', 'b.jpg')

    await waitFor(() => expect(sent).toHaveLength(1))
    expect(screen.getByRole('status')).toHaveTextContent('送信中')
    expect(screen.getByText('送信待ち')).toBeInTheDocument()
    expect(sentName(sent[0])).toBe('a.jpg')

    await sent[0].succeed({ addTrialImage: image(1) })

    await waitFor(() => expect(sent).toHaveLength(2))
    expect(sentName(sent[1])).toBe('b.jpg')
    expect(onChanged).toHaveBeenCalledTimes(1)

    await sent[1].succeed({ addTrialImage: image(2) })

    expect(screen.queryByRole('status')).not.toBeInTheDocument()
    expect(thumbnails()).toEqual([image(1).url, image(2).url])
  })

  it('工程の画像は addStepImage で送る', async () => {
    const { sent } = renderGallery([], { kind: 'step', trialId: 'trial-1', stepId: 'step-1' })

    select('a.jpg')

    await waitFor(() => expect(sent).toHaveLength(1))
    expect(sent[0].operation.variables).toMatchObject({ trialId: 'trial-1', stepId: 'step-1' })
    await sent[0].succeed({ addStepImage: image(1) })
    expect(thumbnails()).toEqual([image(1).url])
  })

  it('送信済みの画像は、一覧に現れた後は一覧に従う', async () => {
    const { sent, list } = renderGallery()
    select('a.jpg')
    await waitFor(() => expect(sent).toHaveLength(1))
    await sent[0].succeed({ addTrialImage: image(1) })

    list([image(1)])
    expect(thumbnails()).toEqual([image(1).url])

    list([])
    expect(thumbnails()).toEqual([])
  })

  it('失敗した画像だけをやり直せ、成功した画像は残り、送り直さない', async () => {
    const { sent } = renderGallery()
    select('a.jpg', 'b.jpg')
    await waitFor(() => expect(sent).toHaveLength(1))
    await sent[0].succeed({ addTrialImage: image(1) })
    await waitFor(() => expect(sent).toHaveLength(2))

    await sent[1].fail('画像が大きすぎます')

    expect(screen.getByRole('alert')).toHaveTextContent('b.jpg: 画像が大きすぎます')
    expect(thumbnails()).toEqual([image(1).url])

    fireEvent.click(screen.getByRole('button', { name: 'やり直す' }))
    await waitFor(() => expect(sent).toHaveLength(3))
    expect(sentName(sent[2])).toBe('b.jpg')
    await sent[2].succeed({ addTrialImage: image(2) })

    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(thumbnails()).toEqual([image(1).url, image(2).url])
    expect(sent).toHaveLength(3)
  })

  it('読めない画像は使えない形式だと示し、やり直しは出さず、次の画像を送る', async () => {
    vi.mocked(resizeToJpeg).mockRejectedValueOnce(new UnsupportedImageError())
    const { sent } = renderGallery()

    select('a.heic', 'b.jpg')

    await waitFor(() => expect(sent).toHaveLength(1))
    expect(sentName(sent[0])).toBe('b.jpg')
    expect(screen.getByRole('alert')).toHaveTextContent('a.heic: 使えない形式の画像です')
    expect(screen.queryByRole('button', { name: 'やり直す' })).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: '閉じる' }))
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('残りの枚数を超えて選ぶと、超えた分を追加せずに知らせ、追加の操作を隠す', async () => {
    const { sent } = renderGallery(images(8))

    select('a.jpg', 'b.jpg', 'c.jpg')

    expect(screen.getByText('画像は10枚までのため、1枚は追加しませんでした')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: '写真を選ぶ' })).not.toBeInTheDocument()

    await waitFor(() => expect(sent).toHaveLength(1))
    await sent[0].succeed({ addTrialImage: image(9) })
    await waitFor(() => expect(sent).toHaveLength(2))
    await sent[1].succeed({ addTrialImage: image(10) })
    expect(sent).toHaveLength(2)
  })

  it('10 枚あるときは追加の操作を表示しない', () => {
    renderGallery(images(10))

    expect(screen.queryByRole('button', { name: '撮影する' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: '写真を選ぶ' })).not.toBeInTheDocument()
  })

  it('拡大表示から、確認してから削除する', async () => {
    const { sent, onChanged } = renderGallery(images(2))

    fireEvent.click(screen.getByRole('button', { name: '画像 1' }))
    const dialog = screen.getByRole('dialog')
    expect(within(dialog).getByRole('img')).toHaveAttribute('src', image(1).url)

    fireEvent.click(within(dialog).getByRole('button', { name: '削除' }))
    expect(within(dialog).getByText('この画像を削除しますか？')).toBeInTheDocument()
    expect(sent).toHaveLength(0)

    fireEvent.click(within(dialog).getByRole('button', { name: '削除する' }))
    expect(sent[0].operation.variables).toEqual({ id: 'image-1' })
    await sent[0].succeed({ removeImage: 'image-1' })

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(thumbnails()).toEqual([image(2).url])
    expect(onChanged).toHaveBeenCalledTimes(1)
  })

  it('削除に失敗したら拡大表示に理由を出し、画像を残す', async () => {
    const { sent } = renderGallery(images(1))
    fireEvent.click(screen.getByRole('button', { name: '画像 1' }))
    fireEvent.click(screen.getByRole('button', { name: '削除' }))
    fireEvent.click(screen.getByRole('button', { name: '削除する' }))

    await sent[0].fail('画像が見つかりません')

    expect(within(screen.getByRole('dialog')).getByRole('alert')).toHaveTextContent(
      '画像が見つかりません',
    )
  })

  describe('URL の期限切れ', () => {
    const fresh = { id: 'image-1', url: 'https://storage.test/1?sig=2' }

    it('読み込みに失敗したら一度だけ URL を取り直し、新しい URL で表示する', () => {
      const { onUrlExpired, list } = renderGallery(images(1))

      fireEvent.error(screen.getByRole('img'))
      expect(onUrlExpired).toHaveBeenCalledTimes(1)
      expect(screen.getByText('画像を読み込めません')).toBeInTheDocument()

      list([fresh])
      fireEvent.load(screen.getByRole('img'))
      expect(thumbnails()).toEqual([fresh.url])

      // 一度読み込めた後の期限切れは、また取り直す
      fireEvent.error(screen.getByRole('img'))
      expect(onUrlExpired).toHaveBeenCalledTimes(2)
    })

    it('取り直した URL が同じでも、もう一度読み込む', () => {
      const { list } = renderGallery(images(1))
      fireEvent.error(screen.getByRole('img'))

      list([{ ...image(1) }])
      fireEvent.load(screen.getByRole('img'))

      expect(thumbnails()).toEqual([image(1).url])
      expect(screen.queryByText('画像を読み込めません')).not.toBeInTheDocument()
    })

    it('取り直しに失敗しても、読み込めない表示から再読み込みできる', () => {
      const { onUrlExpired } = renderGallery(images(1))
      fireEvent.error(screen.getByRole('img'))

      fireEvent.click(screen.getByRole('button', { name: '再読み込み' }))
      expect(onUrlExpired).toHaveBeenCalledTimes(2)
    })

    it('取り直しても失敗したら、勝手に取り直しを繰り返さず、再読み込みできる', () => {
      const { onUrlExpired, list } = renderGallery(images(1))
      fireEvent.error(screen.getByRole('img'))
      list([fresh])
      fireEvent.error(screen.getByRole('img'))

      expect(screen.getByText('画像を読み込めません')).toBeInTheDocument()
      expect(onUrlExpired).toHaveBeenCalledTimes(1)

      list([{ ...fresh, url: 'https://storage.test/1?sig=3' }])
      fireEvent.error(screen.getByRole('img'))
      expect(screen.getByText('画像を読み込めません')).toBeInTheDocument()
      expect(onUrlExpired).toHaveBeenCalledTimes(1)

      fireEvent.click(screen.getByRole('button', { name: '再読み込み' }))
      expect(onUrlExpired).toHaveBeenCalledTimes(2)
      list([{ ...fresh, url: 'https://storage.test/1?sig=4' }])
      expect(screen.getByRole('img')).toBeInTheDocument()
    })

    it('読み込めない画像も、拡大表示を開いて削除できる', async () => {
      const { sent, list } = renderGallery(images(1))
      fireEvent.error(screen.getByRole('img'))
      list([fresh])
      fireEvent.error(screen.getByRole('img'))

      fireEvent.click(screen.getByRole('button', { name: '画像 1' }))
      const dialog = screen.getByRole('dialog')
      fireEvent.click(within(dialog).getByRole('button', { name: '削除' }))
      fireEvent.click(within(dialog).getByRole('button', { name: '削除する' }))
      expect(sent[0].operation.variables).toEqual({ id: 'image-1' })
      await sent[0].succeed({ removeImage: 'image-1' })

      expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
      expect(screen.queryByText('画像を読み込めません')).not.toBeInTheDocument()
    })
  })
})
