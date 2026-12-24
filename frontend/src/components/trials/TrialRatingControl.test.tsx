import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { Provider } from 'urql'
import { describe, expect, it, vi } from 'vitest'

import { TrialRatingControl } from './TrialRatingControl'
import { createMockClient, createRecordingClient, MockGraphQLError } from '../../../test/mocks/urql'

const rated = (myRating: number) => ({
  rateTrial: { id: 't1', myRating, otherReviewCount: 1, weightedAverageRating: 3.5 },
})

const setup = (client: ReturnType<typeof createMockClient>, rating: number | null = null) => {
  const onRated = vi.fn()
  render(
    <Provider value={client}>
      <TrialRatingControl trialId="t1" rating={rating} onRated={onRated} />
    </Provider>,
  )
  return { onRated }
}

describe('TrialRatingControl', () => {
  it('星0〜5を選べるラジオとして表示し、自分の星を選択状態にする', () => {
    setup(createMockClient({}), 3)

    expect(screen.getAllByRole('radio')).toHaveLength(6)
    expect(screen.getByRole('radio', { name: '星3' })).toBeChecked()
    expect(screen.getByRole('radio', { name: '星0' })).not.toBeChecked()
  })

  it('未レビューのときはどの星も選択されず、星0とは区別される', () => {
    setup(createMockClient({}), null)

    screen.getAllByRole('radio').forEach((radio) => expect(radio).not.toBeChecked())
    expect(screen.getByText('まだ星をつけていません')).toBeInTheDocument()
  })

  it('星を押すと rateTrial を送り、最新の集計を onRated に渡す', async () => {
    const { client, operations } = createRecordingClient({ RateTrial: rated(5) })
    const { onRated } = setup(client)

    fireEvent.click(screen.getByRole('radio', { name: '星5' }))

    await waitFor(() => expect(onRated).toHaveBeenCalledTimes(1))
    expect(operations[0]).toEqual({ name: 'RateTrial', variables: { trialId: 't1', rating: 5 } })
    expect(onRated).toHaveBeenCalledWith({
      myRating: 5,
      otherReviewCount: 1,
      weightedAverageRating: 3.5,
    })
  })

  it('星0も送れる', async () => {
    const { client, operations } = createRecordingClient({ RateTrial: rated(0) })
    setup(client, 4)

    fireEvent.click(screen.getByRole('radio', { name: '星0' }))

    await waitFor(() => expect(operations).toHaveLength(1))
    expect(operations[0].variables).toEqual({ trialId: 't1', rating: 0 })
  })

  it('矢印キーで隣の星に移って送る', async () => {
    const { client, operations } = createRecordingClient({ RateTrial: rated(3) })
    setup(client, 2)

    fireEvent.keyDown(screen.getByRole('radio', { name: '星2' }), { key: 'ArrowRight' })

    await waitFor(() => expect(operations).toHaveLength(1))
    expect(operations[0].variables).toEqual({ trialId: 't1', rating: 3 })
  })

  it('送信に失敗したらエラーを表示し、星を送信前の表示に戻す', async () => {
    const { onRated } = setup(
      createMockClient({ RateTrial: new MockGraphQLError('完成した試行だけに星をつけられます') }),
      2,
    )

    fireEvent.click(screen.getByRole('radio', { name: '星4' }))

    expect(await screen.findByRole('alert')).toHaveTextContent('完成した試行だけに星をつけられます')
    expect(screen.getByRole('radio', { name: '星2' })).toBeChecked()
    expect(screen.getByRole('radio', { name: '星4' })).not.toBeChecked()
    expect(onRated).not.toHaveBeenCalled()
  })

  it('送信中に別の星を押しても、先の送信を優先し、見た目は送信中の星のまま', async () => {
    const { client, operations } = createRecordingClient({ RateTrial: rated(4) })
    setup(client, 1)

    fireEvent.click(screen.getByRole('radio', { name: '星4' }))
    fireEvent.click(screen.getByRole('radio', { name: '星5' }))

    expect(screen.getByRole('radio', { name: '星4' })).toBeChecked()
    expect(screen.getByRole('radio', { name: '星4' })).toHaveAttribute('aria-disabled', 'true')
    await waitFor(() => expect(operations).toHaveLength(1))
  })
})
