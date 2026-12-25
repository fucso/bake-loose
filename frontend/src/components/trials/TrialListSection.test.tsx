import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { MemoryRouter } from 'react-router-dom'
import { cacheExchange, Client, Provider } from 'urql'
import { pipe, tap } from 'wonka'
import { describe, expect, it } from 'vitest'

import {
  createMockClient,
  createMockExchange,
  MockGraphQLError,
  type MockQueryResponses,
} from '../../../test/mocks/urql'
import { TrialListSection } from './TrialListSection'

/** アプリと同じ cacheExchange を挟み、ネットワークに届いた操作名を記録する Client。`responses` は呼び出しごとに読み直す */
const createCachingClient = (responses: MockQueryResponses, sent: string[]) => {
  const mockExchange = createMockExchange(responses)
  return new Client({
    url: 'http://mock.test/graphql',
    exchanges: [
      cacheExchange,
      (input) => (ops$) =>
        mockExchange(input)(
          pipe(
            ops$,
            tap((operation) => {
              if (operation.kind !== 'teardown') {
                sent.push(operation.kind)
              }
            }),
          ),
        ),
    ],
  })
}

const renderSection = (client: Client) => {
  return render(
    <Provider value={client}>
      <MemoryRouter>
        <TrialListSection projectId="project-1" />
      </MemoryRouter>
    </Provider>,
  )
}

describe('TrialListSection', () => {
  it('完了済みの Trial にだけレビューの集計をカードに表示する', async () => {
    const client = createMockClient({
      TrialsByProject: {
        trialsByProject: [
          {
            id: 'trial-1',
            name: '記録中',
            status: 'IN_PROGRESS',
            completedAt: null,
            myRating: null,
            otherReviewCount: 0,
            weightedAverageRating: null,
          },
          {
            id: 'trial-2',
            name: '完了',
            status: 'COMPLETED',
            completedAt: '2026-03-01T09:30:00+09:00',
            myRating: 5,
            otherReviewCount: 4,
            weightedAverageRating: 3.6666,
          },
        ],
      },
    })
    renderSection(client)

    expect(await screen.findByText('★3.7 ・ 自分 ★5 ・ 他の人 4件')).toBeInTheDocument()
    expect(screen.getAllByText(/他の人/)).toHaveLength(1)
  })

  it('取得したTrialをカード一覧として表示する', async () => {
    const client = createMockClient({
      TrialsByProject: {
        trialsByProject: [
          { id: 'trial-1', name: '加水率70%', status: 'IN_PROGRESS', completedAt: null },
          {
            id: 'trial-2',
            name: null,
            status: 'COMPLETED',
            completedAt: '2026-03-01T09:30:00+09:00',
          },
        ],
      },
    })

    renderSection(client)

    await waitFor(() => {
      expect(screen.getByText('加水率70%')).toBeInTheDocument()
    })
    expect(screen.getByText('名称未設定の試行')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: /加水率70%/ })).toHaveAttribute(
      'href',
      '/projects/project-1/trials/trial-1',
    )
  })

  it('Trialが0件の場合は空状態を表示する', async () => {
    const client = createMockClient({
      TrialsByProject: { trialsByProject: [] },
    })

    renderSection(client)

    await waitFor(() => {
      expect(screen.getByText('まだ試行がありません')).toBeInTheDocument()
    })
  })

  it('取得に失敗した場合はエラー状態を再試行ボタンとともに表示する', async () => {
    const client = createMockClient({
      TrialsByProject: new MockGraphQLError('network error'),
    })

    renderSection(client)

    await waitFor(() => {
      expect(screen.getByText('試行の取得に失敗しました')).toBeInTheDocument()
    })
    expect(screen.getByRole('button', { name: '再試行' })).toBeInTheDocument()
  })

  it('新しい試行ボタンで作成モーダルが開く', async () => {
    const client = createMockClient({
      TrialsByProject: { trialsByProject: [] },
    })

    renderSection(client)

    await waitFor(() => {
      expect(screen.getByText('まだ試行がありません')).toBeInTheDocument()
    })
    expect(screen.queryByText('新しい試行')).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: '最初の試行を記録する' }))

    expect(await screen.findByText('新しい試行')).toBeInTheDocument()
    expect(screen.getByLabelText('試行名（任意）')).toBeInTheDocument()
    expect(screen.getByLabelText('メモ（任意）')).toBeInTheDocument()
  })

  it('作成に成功するとモーダルが閉じて一覧に反映される', async () => {
    const client = createMockClient({
      TrialsByProject: {
        trialsByProject: [
          { id: 'trial-1', name: '加水率70%', status: 'IN_PROGRESS', completedAt: null },
        ],
      },
      CreateTrial: { createTrial: { id: 'trial-2' } },
    })

    renderSection(client)

    await waitFor(() => {
      expect(screen.getByText('加水率70%')).toBeInTheDocument()
    })

    fireEvent.click(screen.getByRole('button', { name: '+ 新しい試行' }))
    fireEvent.click(await screen.findByRole('button', { name: '作成' }))

    await waitFor(() => {
      expect(screen.queryByLabelText('試行名（任意）')).not.toBeInTheDocument()
    })
    expect(screen.getByText('加水率70%')).toBeInTheDocument()
  })

  it('作成に成功すると既存の一覧を表示したまま一度だけ再取得し、新しいTrialを反映する', async () => {
    const sent: string[] = []
    const responses: MockQueryResponses = {
      TrialsByProject: {
        trialsByProject: [
          {
            __typename: 'Trial',
            id: 'trial-1',
            name: '加水率70%',
            status: 'IN_PROGRESS',
            completedAt: null,
          },
        ],
      },
      CreateTrial: { createTrial: { __typename: 'Trial', id: 'trial-2' } },
    }
    renderSection(createCachingClient(responses, sent))

    await waitFor(() => {
      expect(screen.getByText('加水率70%')).toBeInTheDocument()
    })
    responses.TrialsByProject = {
      trialsByProject: [
        ...(responses.TrialsByProject as { trialsByProject: unknown[] }).trialsByProject,
        { __typename: 'Trial', id: 'trial-2', name: '加水率72%', status: 'IN_PROGRESS', completedAt: null },
      ],
    }

    fireEvent.click(screen.getByRole('button', { name: '+ 新しい試行' }))
    fireEvent.click(await screen.findByRole('button', { name: '作成' }))

    expect(await screen.findByText('加水率72%')).toBeInTheDocument()
    expect(screen.queryByText('読み込み中...')).not.toBeInTheDocument()
    expect(sent.filter((kind) => kind === 'query')).toHaveLength(2)
  })

  it('Trialが0件の状態から作成しても一覧に反映される', async () => {
    const sent: string[] = []
    const responses: MockQueryResponses = {
      TrialsByProject: { trialsByProject: [] },
      CreateTrial: { createTrial: { __typename: 'Trial', id: 'trial-1' } },
    }
    renderSection(createCachingClient(responses, sent))

    await waitFor(() => {
      expect(screen.getByText('まだ試行がありません')).toBeInTheDocument()
    })
    responses.TrialsByProject = {
      trialsByProject: [
        { __typename: 'Trial', id: 'trial-1', name: '加水率70%', status: 'IN_PROGRESS', completedAt: null },
      ],
    }

    fireEvent.click(screen.getByRole('button', { name: '最初の試行を記録する' }))
    fireEvent.click(await screen.findByRole('button', { name: '作成' }))

    expect(await screen.findByText('加水率70%')).toBeInTheDocument()
  })

  it('一覧の取得に失敗した状態から作成すると一覧を取り直す', async () => {
    const sent: string[] = []
    const responses: MockQueryResponses = {
      TrialsByProject: new MockGraphQLError('network error'),
      CreateTrial: { createTrial: { __typename: 'Trial', id: 'trial-1' } },
    }
    renderSection(createCachingClient(responses, sent))

    await waitFor(() => {
      expect(screen.getByText('試行の取得に失敗しました')).toBeInTheDocument()
    })
    responses.TrialsByProject = {
      trialsByProject: [
        { __typename: 'Trial', id: 'trial-1', name: '加水率70%', status: 'IN_PROGRESS', completedAt: null },
      ],
    }

    fireEvent.click(screen.getByRole('button', { name: '+ 新しい試行' }))
    fireEvent.click(await screen.findByRole('button', { name: '作成' }))

    expect(await screen.findByText('加水率70%')).toBeInTheDocument()
    expect(screen.queryByText('試行の取得に失敗しました')).not.toBeInTheDocument()
  })
})
