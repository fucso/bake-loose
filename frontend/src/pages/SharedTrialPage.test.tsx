import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { MemoryRouter, Route, Routes } from 'react-router-dom'
import { Provider } from 'urql'
import { describe, expect, it } from 'vitest'

import { AuthContext, type AuthState } from '@/auth/auth-context'
import SharedTrialPage from './SharedTrialPage'
import { createMockClient, createRecordingClient, MockGraphQLError, type MockQueryResponses } from '../../test/mocks/urql'

const TRIAL_ID = '11111111-1111-4111-8111-111111111111'

const sharedTrial = (overrides: Record<string, unknown> = {}) => ({
  sharedTrial: {
    id: TRIAL_ID,
    name: '加水率70%',
    completedAt: '2026-01-01T12:00:00+09:00',
    myRating: null,
    canReview: true,
    ...overrides,
  },
})

const auth = (overrides: Partial<AuthState> = {}): AuthState => ({
  loading: false,
  uid: null,
  signedOutByUser: false,
  signIn: async () => {},
  signOut: async () => {},
  ...overrides,
})

const renderPage = (
  client: ReturnType<typeof createMockClient>,
  state: AuthState = auth(),
  path = `/shared/${TRIAL_ID}`,
) =>
  render(
    <AuthContext.Provider value={state}>
      <Provider value={client}>
        <MemoryRouter initialEntries={[path]}>
          <Routes>
            <Route path="/shared/:trialId" element={<SharedTrialPage />} />
          </Routes>
        </MemoryRouter>
      </Provider>
    </AuthContext.Provider>,
  )

const responses = (data: unknown): MockQueryResponses => ({ SharedTrial: data })

describe('SharedTrialPage', () => {
  it('未レビューなら名前・完了日・星の入力を表示し、平均や件数は出さない', async () => {
    renderPage(createMockClient(responses(sharedTrial())))

    expect(await screen.findByRole('heading', { name: '加水率70%' })).toBeInTheDocument()
    expect(screen.getByText(/完了日時: 2026\/01\/01/)).toBeInTheDocument()
    expect(screen.getAllByRole('radio')).toHaveLength(5)
    screen.getAllByRole('radio').forEach((radio) => expect(radio).not.toBeChecked())
    expect(screen.queryByText(/平均|他の人|件/)).not.toBeInTheDocument()
  })

  it('名前が未設定なら代替名を表示する', async () => {
    renderPage(createMockClient(responses(sharedTrial({ name: null }))))
    expect(await screen.findByRole('heading', { name: '名称未設定の試行' })).toBeInTheDocument()
  })

  it('レビュー済みなら自分の星を選択状態にする', async () => {
    renderPage(createMockClient(responses(sharedTrial({ myRating: 4 }))))
    expect(await screen.findByRole('radio', { name: '星4' })).toBeChecked()
  })

  it('未ログインでは、ログインの導線を示す', async () => {
    renderPage(createMockClient(responses(sharedTrial())))
    expect(await screen.findByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'プロジェクト一覧へ' })).not.toBeInTheDocument()
  })

  it('ログイン中はログインの導線を出さず、アプリへの導線を出す', async () => {
    renderPage(createMockClient(responses(sharedTrial())), auth({ uid: 'u1' }))
    await screen.findByRole('radio', { name: '星1' })
    expect(screen.queryByRole('button', { name: 'Google でログイン' })).not.toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'プロジェクト一覧へ' })).toHaveAttribute('href', '/projects')
  })

  it('ログインのボタンを押すと signIn を呼び、失敗したら知らせる', async () => {
    let called = 0
    renderPage(
      createMockClient(responses(sharedTrial())),
      auth({
        signIn: () => {
          called += 1
          return Promise.reject(new Error('popup closed'))
        },
      }),
    )
    fireEvent.click(await screen.findByRole('button', { name: 'Google でログイン' }))
    expect(await screen.findByText('ログインに失敗しました')).toBeInTheDocument()
    expect(called).toBe(1)
  })

  it('canReview が false なら、つけた星を固定で出してログインを促し、星の入力は出さない', async () => {
    renderPage(createMockClient(responses(sharedTrial({ canReview: false, myRating: 4 }))))
    expect(
      await screen.findByText('このブラウザからはレビュー済みです。変更するにはログインしてください'),
    ).toBeInTheDocument()
    expect(screen.queryByRole('radio')).not.toBeInTheDocument()
    expect(screen.getByRole('img', { name: 'このブラウザでつけた星: 4' })).toHaveTextContent('★★★★☆')
    expect(screen.getByRole('button', { name: 'Google でログイン' })).toBeInTheDocument()
  })

  it('星を選んで決定すると rateSharedTrial を送り、選択状態を更新する', async () => {
    const { client, operations } = createRecordingClient({
      SharedTrial: sharedTrial(),
      RateSharedTrial: { rateSharedTrial: { id: TRIAL_ID, myRating: 5 } },
    })
    renderPage(client)

    fireEvent.click(await screen.findByRole('radio', { name: '星5' }))
    fireEvent.click(screen.getByRole('button', { name: '決定' }))

    await waitFor(() => expect(screen.getByRole('radio', { name: '星5' })).toBeChecked())
    expect(operations.find((op) => op.name === 'RateSharedTrial')?.variables).toEqual({
      trialId: TRIAL_ID,
      rating: 5,
    })
  })

  it('送信に失敗したらエラーを表示し、星を送信前に戻す', async () => {
    renderPage(
      createMockClient({
        SharedTrial: sharedTrial({ myRating: 2 }),
        RateSharedTrial: new MockGraphQLError('この Trial はレビュー済みです。変更するにはログインしてください'),
      }),
    )

    fireEvent.click(await screen.findByRole('radio', { name: '星5' }))
    fireEvent.click(screen.getByRole('button', { name: '決定' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('レビュー済みです')
    expect(screen.getByRole('radio', { name: '星2' })).toBeChecked()
  })

  it('送信が REVIEWED_LOGIN_REQUIRED で拒否されたら、レビュー済みの案内に切り替える', async () => {
    // 拒否のあとの再取得では、別のタブでログイン中につけた星 4 が返る
    let rejected = false
    renderPage(
      createMockClient({
        get SharedTrial() {
          return rejected ? sharedTrial({ myRating: 4, canReview: false }) : sharedTrial()
        },
        get RateSharedTrial() {
          rejected = true
          return new MockGraphQLError('この Trial はレビュー済みです', 'REVIEWED_LOGIN_REQUIRED')
        },
      }),
    )

    fireEvent.click(await screen.findByRole('radio', { name: '星2' }))
    fireEvent.click(screen.getByRole('button', { name: '決定' }))

    expect(
      await screen.findByText('このブラウザからはレビュー済みです。変更するにはログインしてください'),
    ).toBeInTheDocument()
    expect(await screen.findByRole('img', { name: 'このブラウザでつけた星: 4' })).toBeInTheDocument()
    expect(screen.queryByRole('radio')).not.toBeInTheDocument()
  })

  it('存在しない・完成していない Trial は、同じ「見つからない」表示にする', async () => {
    renderPage(createMockClient(responses(new MockGraphQLError('指定された Trial が見つかりません', 'NOT_FOUND'))))
    expect(await screen.findByText('指定された試行が見つかりません')).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'プロジェクト一覧へ' })).not.toBeInTheDocument()
  })

  it('見つからない表示でも、ログイン中ならアプリへの導線を出す', async () => {
    renderPage(
      createMockClient(responses(new MockGraphQLError('見つかりません', 'NOT_FOUND'))),
      auth({ uid: 'u1' }),
    )
    await screen.findByText('指定された試行が見つかりません')
    expect(screen.getByRole('link', { name: 'プロジェクト一覧へ' })).toBeInTheDocument()
  })

  it('UUID でない ID は、問い合わせずに見つからない表示にする', () => {
    const { client, operations } = createRecordingClient({})
    renderPage(client, auth(), '/shared/not-a-uuid')
    expect(screen.getByText('指定された試行が見つかりません')).toBeInTheDocument()
    expect(operations).toHaveLength(0)
  })

  it('取得に失敗したら再試行できる', async () => {
    renderPage(createMockClient(responses(new MockGraphQLError('内部エラー'))))
    expect(await screen.findByText('試行の取得に失敗しました')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: '再試行' })).toBeInTheDocument()
  })

  it('認証の判定中は問い合わせない', () => {
    const { client, operations } = createRecordingClient(responses(sharedTrial()))
    renderPage(client, auth({ loading: true }))
    expect(screen.getByRole('status')).toBeInTheDocument()
    expect(operations).toHaveLength(0)
  })
})
