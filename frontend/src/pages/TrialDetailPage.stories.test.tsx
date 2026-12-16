import { render, screen } from '@testing-library/react'
import { composeStories } from '@storybook/react-vite'
import { describe, expect, it } from 'vitest'

import * as stories from './TrialDetailPage.stories'

const { NotFound, LoadError, ...displayStories } = composeStories(stories)

// 画面が trialId や応答の食い違いで「見つかりません」になると、story が見せたい状態
// （記録中・完了・工程なし）を確認できなくなる。story とページの前提がずれたことを検知する
describe('TrialDetailPage stories', () => {
  it.each(Object.entries(displayStories))('%s は Trial を表示する', async (_name, Story) => {
    render(<Story />)

    expect(await screen.findByRole('heading', { level: 1 })).toBeInTheDocument()
    expect(screen.queryByText('指定された試行が見つかりません')).not.toBeInTheDocument()
  })

  it('NotFound は見つからない状態を表示する', async () => {
    render(<NotFound />)

    expect(await screen.findByText('指定された試行が見つかりません')).toBeInTheDocument()
  })

  it('LoadError は取得失敗を再試行ボタンつきで表示する', async () => {
    render(<LoadError />)

    expect(await screen.findByText('試行の取得に失敗しました')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: '再試行' })).toBeInTheDocument()
  })
})
