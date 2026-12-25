import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { Provider } from 'urql'
import { describe, expect, it, vi } from 'vitest'

import { TrialRatingControl } from './TrialRatingControl'
import {
  createHandlerClient,
  createMockClient,
  createRecordingClient,
  MockGraphQLError,
} from '../../../test/mocks/urql'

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

const star = (value: number) => screen.getByRole('radio', { name: `星${value}` })
const button = (name: 'クリア' | '決定') => screen.getByRole('button', { name })
const litStars = () => screen.getAllByRole('radio').filter((radio) => radio.textContent === '★').length

describe('TrialRatingControl', () => {
  it('5つの星を表示し、保存済みの星まで点灯する', () => {
    setup(createMockClient({}), 3)

    expect(screen.getAllByRole('radio')).toHaveLength(5)
    expect(star(3)).toBeChecked()
    expect(litStars()).toBe(3)
    expect(button('決定')).toBeDisabled()
  })

  it('保存がないときは星が点灯せず、まだ星をつけていないと伝える', () => {
    setup(createMockClient({}), null)

    expect(litStars()).toBe(0)
    expect(screen.getByText('まだ星をつけていません')).toBeInTheDocument()
    expect(button('決定')).toBeDisabled()
  })

  it('保存がないまま星を選んでもクリアしても、まだ星をつけていないと伝え続ける', () => {
    setup(createMockClient({}), null)

    fireEvent.click(star(3))
    expect(screen.getByText('まだ星をつけていません')).toBeInTheDocument()
    fireEvent.click(button('クリア'))
    expect(screen.getByText('まだ星をつけていません')).toBeInTheDocument()
  })

  it('星を押しても点灯が変わるだけで、送信しない', () => {
    const { client, operations } = createRecordingClient({ RateTrial: rated(4) })
    setup(client, 1)

    fireEvent.click(star(4))

    expect(star(4)).toBeChecked()
    expect(litStars()).toBe(4)
    expect(button('決定')).toBeEnabled()
    expect(operations).toHaveLength(0)
  })

  it('保存済みの星を選び直すと、決定を押せない', () => {
    setup(createMockClient({}), 2)

    fireEvent.click(star(4))
    fireEvent.click(star(2))

    expect(button('決定')).toBeDisabled()
  })

  it('決定を押すと rateTrial を送り、最新の集計を onRated に渡す', async () => {
    const { client, operations } = createRecordingClient({ RateTrial: rated(5) })
    const { onRated } = setup(client)

    fireEvent.click(star(5))
    fireEvent.click(button('決定'))

    await waitFor(() => expect(onRated).toHaveBeenCalledTimes(1))
    expect(operations).toEqual([{ name: 'RateTrial', variables: { trialId: 't1', rating: 5 } }])
    expect(onRated).toHaveBeenCalledWith({
      myRating: 5,
      otherReviewCount: 1,
      weightedAverageRating: 3.5,
    })
  })

  it.each([4, null])('保存が %s のとき、クリアして決定すると星0を送る', async (saved) => {
    const { client, operations } = createRecordingClient({ RateTrial: rated(0) })
    setup(client, saved)

    fireEvent.click(button('クリア'))
    expect(litStars()).toBe(0)
    expect(operations).toHaveLength(0)
    fireEvent.click(button('決定'))

    await waitFor(() => expect(operations).toHaveLength(1))
    expect(operations[0].variables).toEqual({ trialId: 't1', rating: 0 })
  })

  it.each([
    [2, 'ArrowRight', 3],
    [2, 'ArrowLeft', 1],
    [5, 'ArrowDown', 1],
    [1, 'ArrowUp', 5],
  ])('星%s で %s を押すと星%s に移り、送信しない', (from, key, to) => {
    const { client, operations } = createRecordingClient({ RateTrial: rated(to) })
    setup(client, from)

    fireEvent.keyDown(star(from), { key })

    expect(star(to)).toBeChecked()
    expect(star(to)).toHaveFocus()
    expect(star(to)).toHaveAttribute('tabindex', '0')
    expect(operations).toHaveLength(0)
  })

  it('送信に失敗したらエラーを表示し、保存済みの星に戻す', async () => {
    const { onRated } = setup(
      createMockClient({ RateTrial: new MockGraphQLError('完成した試行だけに星をつけられます') }),
      2,
    )

    fireEvent.click(star(4))
    fireEvent.click(button('決定'))

    expect(await screen.findByRole('alert')).toHaveTextContent('完成した試行だけに星をつけられます')
    expect(star(2)).toBeChecked()
    expect(litStars()).toBe(2)
    expect(button('決定')).toBeDisabled()
    expect(onRated).not.toHaveBeenCalled()
  })

  it('送信中はすべての操作を止め、送信中の星を表示したまま、二重に送らない', async () => {
    const operations: unknown[] = []
    const client = createHandlerClient(
      (operation) => {
        operations.push(operation.variables)
        return { data: rated(4) }
      },
      { delayMs: 10 },
    )
    const { onRated } = setup(client, 1)

    fireEvent.click(star(4))
    const submit = button('決定')
    fireEvent.click(submit)
    fireEvent.click(submit)

    screen.getAllByRole('radio').forEach((radio) => expect(radio).toBeDisabled())
    expect(button('クリア')).toBeDisabled()
    expect(submit).toBeDisabled()
    expect(litStars()).toBe(4)
    await waitFor(() => expect(onRated).toHaveBeenCalledTimes(1))
    expect(operations).toHaveLength(1)
    expect(button('クリア')).toBeEnabled()
  })
})
