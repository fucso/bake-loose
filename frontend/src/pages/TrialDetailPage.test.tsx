import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { Kind, type OperationDefinitionNode } from 'graphql'
import { MemoryRouter, Route, Routes, useNavigate } from 'react-router-dom'
import { Client, CombinedError, Provider, type Exchange } from 'urql'
import { describe, expect, it } from 'vitest'
import { delay, fromValue, mergeMap, pipe } from 'wonka'

import TrialDetailPage from './TrialDetailPage'
import {
  createHandlerClient,
  createMockClient,
  MockGraphQLError,
  type MockQueryResponses,
} from '../../test/mocks/urql'

const TRIAL_ID = '11111111-1111-4111-8111-111111111111'
const OTHER_TRIAL_ID = '22222222-2222-4222-8222-222222222222'

const trialResponse = {
  trial: {
    id: TRIAL_ID,
    projectId: 'project-1',
    name: '加水率70%',
    memo: '室温24度',
    status: 'IN_PROGRESS',
    completedAt: null,
    images: [],
    steps: [
      {
        id: 'step-2',
        name: '一次発酵',
        position: 1,
        startedAt: null,
        completedAt: null,
        isCompleted: false,
        images: [],
        parameters: [
          {
            id: 'param-2',
            parameterType: 'DURATION',
            content: { type: 'duration', duration: { value: 90, unit: 'minute' }, note: '一次発酵' },
          },
        ],
      },
      {
        id: 'step-1',
        name: 'こね',
        position: 0,
        startedAt: '2026-01-01T09:00:00+09:00',
        completedAt: '2026-01-01T09:30:00+09:00',
        isCompleted: true,
        images: [],
        parameters: [
          {
            id: 'param-1',
            parameterType: 'KEY_VALUE',
            content: {
              type: 'key_value',
              key: '強力粉',
              value: { type: 'quantity', amount: 300, unit: 'g' },
            },
          },
        ],
      },
    ],
  },
}

const completableTrialResponse = {
  trial: {
    ...trialResponse.trial,
    steps: trialResponse.trial.steps.map((step) => ({
      ...step,
      isCompleted: true,
      images: [],
      completedAt: '2026-01-01T09:30:00+09:00',
    })),
  },
}

// 共通の `createMockClient` は同期的に解決し `fetching` 状態が描画されないため、非同期に返す
const createDelayedClient = (responses: Record<string, unknown>) =>
  createHandlerClient((_operation, name) => ({ data: name ? responses[name] : undefined }), {
    delayMs: 10,
  })

const createTwoTrialsClient = (delayMs?: number) =>
  createHandlerClient(
    (operation) => {
      const id = (operation.variables as { id: string }).id
      return {
        data: { trial: { ...trialResponse.trial, id, name: id === TRIAL_ID ? '試行A' : '試行B' } },
      }
    },
    { delayMs },
  )

const GoToOther = () => {
  const navigate = useNavigate()
  return (
    <button type="button" onClick={() => navigate(`/projects/project-1/trials/${OTHER_TRIAL_ID}`)}>
      別の試行へ
    </button>
  )
}

const renderWithNavigation = (client: ReturnType<typeof createMockClient>) =>
  render(
    <Provider value={client}>
      <MemoryRouter initialEntries={[`/projects/project-1/trials/${TRIAL_ID}`]}>
        <GoToOther />
        <Routes>
          <Route path="/projects/:id/trials/:trialId" element={<TrialDetailPage />} />
        </Routes>
      </MemoryRouter>
    </Provider>,
  )

type ScriptedResponse = {
  data?: unknown
  fail?: boolean
  delayMs?: number
}

// リクエストポリシーも渡すため、再取得（network-only）だけを失敗させるといった前後関係を再現できる
const createScriptedClient = (
  resolve: (operationName: string, requestPolicy: string | undefined) => ScriptedResponse,
) => {
  const exchange: Exchange = () => (ops$) =>
    pipe(
      ops$,
      mergeMap((operation) => {
        const definition = operation.query.definitions.find(
          (def): def is OperationDefinitionNode => def.kind === Kind.OPERATION_DEFINITION,
        )
        const response = resolve(definition?.name?.value ?? '', operation.context.requestPolicy)
        return pipe(
          fromValue({
            operation,
            data: response.fail ? undefined : response.data,
            error: response.fail
              ? new CombinedError({ networkError: new Error('offline') })
              : undefined,
            extensions: undefined,
            hasNext: false,
            stale: false,
          }),
          delay(response.delayMs ?? 0),
        )
      }),
    )

  return new Client({ url: 'http://mock.test/graphql', exchanges: [exchange] })
}

const renderPage = (
  client: ReturnType<typeof createMockClient>,
  projectId = 'project-1',
  trialId = TRIAL_ID,
) =>
  render(
    <Provider value={client}>
      <MemoryRouter initialEntries={[`/projects/${projectId}/trials/${trialId}`]}>
        <Routes>
          <Route path="/projects/:id/trials/:trialId" element={<TrialDetailPage />} />
        </Routes>
      </MemoryRouter>
    </Provider>,
  )

describe('TrialDetailPage', () => {
  it('Trialの情報と工程をposition順のタイムラインで表示する', async () => {
    renderPage(createMockClient({ Trial: trialResponse }))

    await waitFor(() => {
      expect(screen.getByRole('heading', { name: '加水率70%' })).toBeInTheDocument()
    })
    expect(screen.getByText('室温24度')).toBeInTheDocument()
    expect(screen.getByText('記録中')).toBeInTheDocument()

    const items = screen.getAllByRole('listitem')
    expect(items[0]).toHaveTextContent('こね')
    expect(items[1]).toHaveTextContent('一次発酵')
  })

  it('記録中の工程のパラメーターを表示し、完了済みの工程は畳む', async () => {
    renderPage(createMockClient({ Trial: trialResponse }))

    await waitFor(() => {
      expect(screen.getByText('90分')).toBeVisible()
    })
    expect(screen.getByText('300g')).not.toBeVisible()
  })

  it('存在しないtrialIdの場合はエラー状態を表示する', async () => {
    renderPage(createMockClient({ Trial: { trial: null } }))

    await waitFor(() => {
      expect(screen.getByText('指定された試行が見つかりません')).toBeInTheDocument()
    })
  })

  it('取得に失敗した場合はエラー状態を再試行ボタンとともに表示する', async () => {
    renderPage(createMockClient({ Trial: new MockGraphQLError('network error') }))

    await waitFor(() => {
      expect(screen.getByText('試行の取得に失敗しました')).toBeInTheDocument()
    })
    expect(screen.getByRole('button', { name: '再試行' })).toBeInTheDocument()
  })

  it('戻るリンクがプロジェクト詳細のパスを指す', () => {
    renderPage(createMockClient({ Trial: trialResponse }))

    expect(screen.getByRole('link', { name: '← 戻る' })).toHaveAttribute(
      'href',
      '/projects/project-1',
    )
  })

  it('URLのプロジェクトIDが実際の所属と異なる場合はTrialのprojectIdへ戻る', async () => {
    renderPage(createMockClient({ Trial: trialResponse }), 'wrong-project')

    await waitFor(() => {
      expect(screen.getByRole('link', { name: '← 戻る' })).toHaveAttribute(
        'href',
        '/projects/project-1',
      )
    })
  })

  it('工程を追加すると再取得でタイムラインの末尾に反映される', async () => {
    // createMockClient はレスポンスを実行時に参照するため、追加後の再取得だけ別の内容を返せる
    const responses: MockQueryResponses = {
      Trial: trialResponse,
      AddStep: { addStep: { id: 'step-3', name: '焼成', position: 2, startedAt: null } },
    }
    renderPage(createMockClient(responses))

    await waitFor(() => {
      expect(screen.getByRole('heading', { name: '加水率70%' })).toBeInTheDocument()
    })

    responses.Trial = {
      trial: {
        ...trialResponse.trial,
        steps: [
          ...trialResponse.trial.steps,
          {
            id: 'step-3',
            name: '焼成',
            position: 2,
            startedAt: null,
            completedAt: null,
            isCompleted: false,
            images: [],
            parameters: [],
          },
        ],
      },
    }

    fireEvent.click(screen.getByRole('button', { name: '+ 工程を追加' }))
    fireEvent.change(screen.getByLabelText('工程名'), { target: { value: '焼成' } })
    fireEvent.click(screen.getByRole('button', { name: '追加' }))

    await waitFor(() => {
      const items = screen.getAllByRole('listitem')
      expect(items[items.length - 1]).toHaveTextContent('焼成')
    })
  })

  it('Trialの更新後の再取得で内容を表示し続け、工程カードの開閉状態を維持する', async () => {
    const client = createDelayedClient({
      Trial: trialResponse,
      UpdateTrial: { updateTrial: { id: TRIAL_ID, name: '加水率70%', memo: '室温24度' } },
    })
    renderPage(client)

    // 初回取得中はスピナーを表示する
    expect(screen.getByRole('status')).toBeInTheDocument()

    await waitFor(() => {
      expect(screen.getByRole('heading', { name: '加水率70%' })).toBeInTheDocument()
    })

    // 畳まれている完了済みの工程を手動で展開する
    fireEvent.click(screen.getByRole('button', { name: /こね/ }))
    expect(screen.getByText('300g')).toBeVisible()

    // 保存すると再取得が走る。その間も内容は表示され続け、開閉状態も維持される
    fireEvent.click(screen.getByRole('button', { name: '編集' }))
    fireEvent.click(screen.getByRole('button', { name: '保存' }))

    await waitFor(() => {
      expect(screen.getByRole('button', { name: '編集' })).toBeInTheDocument()
    })
    expect(screen.queryByRole('status')).not.toBeInTheDocument()
    expect(screen.getByText('300g')).toBeVisible()
  })

  it('完了済みのTrialと工程にも、画像の追加ができる', async () => {
    renderPage(
      createMockClient({
        Trial: {
          trial: {
            ...completableTrialResponse.trial,
            status: 'COMPLETED',
            completedAt: '2026-01-01T12:00:00+09:00',
          },
        },
      }),
    )
    await screen.findByRole('heading', { name: '加水率70%' })
    fireEvent.click(screen.getByRole('button', { name: /こね/ }))

    const trialGallery = screen.getByRole('region', { name: '完成の写真' })
    expect(within(trialGallery).getByRole('button', { name: '写真を選ぶ' })).toBeVisible()
    const stepGallery = screen.getAllByRole('region', { name: '工程の写真' })[0]
    expect(within(stepGallery).getByRole('button', { name: '写真を選ぶ' })).toBeVisible()
  })

  it('工程の画像を削除して再取得しても、工程カードの開閉状態を維持する', async () => {
    let removed = false
    const stepsWithImage = trialResponse.trial.steps.map((step) =>
      step.id === 'step-1'
        ? { ...step, images: [{ id: 'image-1', url: 'https://storage.test/1' }] }
        : step,
    )
    const client = createHandlerClient(
      (_operation, name) => {
        if (name === 'RemoveImage') {
          removed = true
          return { data: { removeImage: 'image-1' } }
        }
        const steps = removed ? trialResponse.trial.steps : stepsWithImage
        return { data: { trial: { ...trialResponse.trial, steps } } }
      },
      { delayMs: 10 },
    )
    renderPage(client)
    await screen.findByRole('heading', { name: '加水率70%' })
    fireEvent.click(screen.getByRole('button', { name: /こね/ }))

    fireEvent.click(screen.getByRole('button', { name: '画像 1' }))
    fireEvent.click(screen.getByRole('button', { name: '削除' }))
    fireEvent.click(screen.getByRole('button', { name: '削除する' }))

    await waitFor(() => expect(screen.queryByAltText('画像 1')).not.toBeInTheDocument())
    expect(screen.getByText('300g')).toBeVisible()
    expect(screen.queryByRole('status')).not.toBeInTheDocument()
  })

  it('Trialの完了処理中は工程の記録操作を出さず、失敗したら戻す', async () => {
    renderPage(
      createScriptedClient((name) => {
        if (name === 'CompleteTrial') {
          return { fail: true, delayMs: 300 }
        }
        return { data: completableTrialResponse }
      }),
    )
    await screen.findByRole('heading', { name: '加水率70%' })
    expect(screen.getByRole('button', { name: '+ 工程を追加' })).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: '完了にする' }))

    await waitFor(() => {
      expect(screen.queryByRole('button', { name: '+ 工程を追加' })).not.toBeInTheDocument()
    })

    // 完了に失敗した場合は、実行できる状態へ戻る
    expect(await screen.findByText('試行の完了に失敗しました')).toBeInTheDocument()
    await waitFor(() => {
      expect(screen.getByRole('button', { name: '+ 工程を追加' })).toBeInTheDocument()
    })
  })

  it('Trialの完了に成功した後に再取得が失敗しても工程の記録操作を出さない', async () => {
    renderPage(
      createScriptedClient((name, requestPolicy) => {
        if (name === 'CompleteTrial') {
          return {
            data: { completeTrial: { id: TRIAL_ID, status: 'COMPLETED', completedAt: null } },
          }
        }
        // 完了後の再取得（network-only）だけを失敗させ、表示は IN_PROGRESS のまま残す
        return requestPolicy === 'network-only' ? { fail: true } : { data: completableTrialResponse }
      }),
    )
    await screen.findByRole('heading', { name: '加水率70%' })

    fireEvent.click(screen.getByRole('button', { name: '完了にする' }))

    expect(await screen.findByText('試行の取得に失敗しました')).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: '加水率70%' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: '+ 工程を追加' })).not.toBeInTheDocument()
  })

  it('最後の未完了の工程を完了すると「完了にする」が表示される', async () => {
    let stepCompleted = false
    renderPage(
      createScriptedClient((name) => {
        if (name === 'CompleteStep') {
          stepCompleted = true
          return {
            data: { completeStep: { id: 'step-2', isCompleted: true, completedAt: null } },
          }
        }
        return { data: stepCompleted ? completableTrialResponse : trialResponse }
      }),
    )
    await screen.findByRole('heading', { name: '加水率70%' })
    expect(screen.queryByRole('button', { name: '完了にする' })).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: '工程を完了にする' }))

    expect(await screen.findByRole('button', { name: '完了にする' })).toBeEnabled()
  })

  it('UUIDでないtrialIdの場合はクエリを送らず見つからない状態を表示する', () => {
    renderPage(createMockClient({ Trial: new MockGraphQLError('Invalid UUID format') }), 'project-1', 'abc')

    expect(screen.getByText('指定された試行が見つかりません')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: '再試行' })).not.toBeInTheDocument()
  })

  it('保存後の再取得に失敗しても内容と工程カードの開閉状態を残し、再試行で復帰する', async () => {
    let refetchCalls = 0
    const client = createHandlerClient(
      (operation, name) => {
        if (name !== 'Trial') {
          return { data: { updateTrial: { id: TRIAL_ID, name: '加水率70%', memo: '室温24度' } } }
        }
        // 保存後の再取得（network-only）の1回目だけ失敗させ、再試行は成功させる
        if (operation.context.requestPolicy === 'network-only') {
          refetchCalls += 1
        }
        return refetchCalls === 1
          ? { error: new CombinedError({ networkError: new Error('offline') }) }
          : { data: trialResponse }
      },
      { delayMs: 0 },
    )
    renderPage(client)

    await waitFor(() => {
      expect(screen.getByRole('heading', { name: '加水率70%' })).toBeInTheDocument()
    })
    fireEvent.click(screen.getByRole('button', { name: /こね/ }))
    fireEvent.click(screen.getByRole('button', { name: '編集' }))
    fireEvent.click(screen.getByRole('button', { name: '保存' }))

    expect(await screen.findByText('試行の取得に失敗しました')).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: '加水率70%' })).toBeInTheDocument()
    expect(screen.getByText('300g')).toBeVisible()

    fireEvent.click(screen.getByRole('button', { name: '再試行' }))
    await waitFor(() => {
      expect(screen.queryByText('試行の取得に失敗しました')).not.toBeInTheDocument()
    })
    expect(screen.getByText('300g')).toBeVisible()
  })

  it('保存に成功して再取得に失敗しても、編集フォームは保存済みの値から始まる', async () => {
    let refetchCalls = 0
    const client = createHandlerClient(
      (operation, name) => {
        if (name !== 'Trial') {
          return { data: { updateTrial: { id: TRIAL_ID, name: '加水率75%', memo: '室温24度' } } }
        }
        if (operation.context.requestPolicy === 'network-only') {
          refetchCalls += 1
        }
        return refetchCalls >= 1
          ? { error: new CombinedError({ networkError: new Error('offline') }) }
          : { data: trialResponse }
      },
      { delayMs: 0 },
    )
    renderPage(client)

    await screen.findByRole('heading', { name: '加水率70%' })
    fireEvent.click(screen.getByRole('button', { name: '編集' }))
    fireEvent.change(screen.getByLabelText('試行名'), { target: { value: '加水率75%' } })
    fireEvent.click(screen.getByRole('button', { name: '保存' }))

    expect(await screen.findByText('試行の取得に失敗しました')).toBeInTheDocument()
    // 再取得できていなくても、保存済みの名前を表示し、編集フォームの初期値にも使う
    expect(screen.getByRole('heading', { name: '加水率75%' })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: '編集' }))
    expect(screen.getByLabelText('試行名')).toHaveValue('加水率75%')
  })

  it('別端末で完了済みのTrialを完了しようとして拒否されたら、再取得して最新の状態にする', async () => {
    let trialCalls = 0
    const client = createHandlerClient((operation, name) => {
      if (name !== 'Trial') {
        return { error: new CombinedError({ graphQLErrors: ['Trialは既に完了しています'] }) }
      }
      if (operation.context.requestPolicy === 'network-only') {
        trialCalls += 1
        return {
          data: { trial: { ...trialResponse.trial, status: 'COMPLETED', completedAt: '2026-01-01T12:00:00+09:00' } },
        }
      }
      return { data: completableTrialResponse }
    }, { delayMs: 0 })
    renderPage(client)

    await screen.findByRole('heading', { name: '加水率70%' })
    fireEvent.click(screen.getByRole('button', { name: '完了にする' }))

    await waitFor(() => {
      expect(screen.queryByRole('button', { name: '完了にする' })).not.toBeInTheDocument()
    })
    expect(trialCalls).toBe(1)
    expect(screen.queryByRole('button', { name: '編集' })).not.toBeInTheDocument()
  })

  it('別のtrialIdへ遷移した直後は前のTrialを表示せずスピナーを出す', async () => {
    renderWithNavigation(createTwoTrialsClient(10))

    expect(await screen.findByRole('heading', { name: '試行A' })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: '別の試行へ' }))

    expect(screen.queryByRole('heading', { name: '試行A' })).not.toBeInTheDocument()
    expect(await screen.findByRole('heading', { name: '試行B' })).toBeInTheDocument()
  })

  it('編集中に別のTrialへ遷移しても編集フォームを持ち越さない', async () => {
    // 遅延のない（キャッシュ済み相当の）クライアント。ローディングを挟まず遷移する
    renderWithNavigation(createTwoTrialsClient())

    await screen.findByRole('heading', { name: '試行A' })
    fireEvent.click(screen.getByRole('button', { name: '編集' }))
    fireEvent.click(screen.getByRole('button', { name: '別の試行へ' }))

    expect(await screen.findByRole('heading', { name: '試行B' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: '保存' })).not.toBeInTheDocument()
  })

  it.each([
    ['ハイフンなし', TRIAL_ID.replace(/-/g, '')],
    ['波括弧', `{${TRIAL_ID}}`],
    ['urn形式', `urn:uuid:${TRIAL_ID}`],
    ['大文字', TRIAL_ID.toUpperCase()],
  ])('バックエンドが受け付ける%sのtrialIdでもTrialを表示する', async (_label, trialId) => {
    renderPage(createMockClient({ Trial: trialResponse }), 'project-1', trialId)

    expect(await screen.findByRole('heading', { name: '加水率70%' })).toBeInTheDocument()
  })

  it.each([
    ['ハイフンの位置が不正', '1111-11111111-4111-8111-111111111111'],
    ['urn接頭辞が大文字', `URN:UUID:${TRIAL_ID}`],
    ['urnと波括弧の併用', `urn:uuid:{${TRIAL_ID}}`],
    ['波括弧つきハイフンなし', `{${TRIAL_ID.replace(/-/g, '')}}`],
  ])('バックエンドが拒否する表記（%s）は見つからない扱いにする', (_label, trialId) => {
    renderPage(createMockClient({ Trial: trialResponse }), 'project-1', trialId)

    expect(screen.getByText('指定された試行が見つかりません')).toBeInTheDocument()
  })

  it('記録中の工程にパラメーターを追加すると再取得してタイムラインに反映する', async () => {
    // 再取得で返す内容を後から差し替えられるよう、レスポンスは同じオブジェクトを使い回す
    const responses: MockQueryResponses = {
      Trial: trialResponse,
      AddParameter: { addParameter: { id: 'param-3' } },
    }
    renderPage(createMockClient(responses))

    await waitFor(() => {
      expect(screen.getByRole('heading', { name: '加水率70%' })).toBeInTheDocument()
    })

    // 記録中の工程（一次発酵）にだけ追加操作が出る
    fireEvent.click(screen.getByRole('button', { name: 'パラメーター追加' }))
    fireEvent.change(screen.getByLabelText('項目名'), { target: { value: '水' } })
    fireEvent.change(screen.getByLabelText('数量'), { target: { value: '210' } })
    fireEvent.change(screen.getByLabelText('単位'), { target: { value: 'g' } })

    const [inProgressStep, completedStep] = trialResponse.trial.steps
    responses.Trial = {
      trial: {
        ...trialResponse.trial,
        steps: [
          {
            ...inProgressStep,
            parameters: [
              ...inProgressStep.parameters,
              {
                id: 'param-3',
                parameterType: 'KEY_VALUE',
                content: {
                  type: 'key_value',
                  key: '水',
                  value: { type: 'quantity', amount: 210, unit: 'g' },
                },
              },
            ],
          },
          completedStep,
        ],
      },
    }

    fireEvent.click(screen.getByRole('button', { name: '保存' }))

    expect(await screen.findByText('210g')).toBeVisible()
  })
})
