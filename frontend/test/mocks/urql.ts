import { CombinedError, Client, type Exchange, type Operation } from 'urql'
import { Kind, type DocumentNode, type OperationDefinitionNode } from 'graphql'
import { delay, map, pipe, tap } from 'wonka'

/**
 * `MockGraphQLError` をレスポンスとして登録すると、対応するクエリ/ミューテーションは
 * データの代わりに GraphQL エラー（`CombinedError`）を返す。エラー状態のテストに使用する。
 *
 * @example
 * const client = createMockClient({ Projects: new MockGraphQLError('failed') })
 */
export class MockGraphQLError {
  constructor(public message: string) {}
}

/**
 * GraphQLクエリ/ミューテーション名をキーに、返却したいレスポンスデータをマッピングしたもの。
 * 例: { GraphqlSmokeTest: { __typename: 'Query' } }
 * エラーレスポンスを返したい場合は値に `MockGraphQLError` を指定する。
 */
export type MockQueryResponses = Record<string, unknown | MockGraphQLError>

const getOperationName = (query: DocumentNode): string | undefined => {
  const definition = query.definitions.find(
    (def): def is OperationDefinitionNode => def.kind === Kind.OPERATION_DEFINITION,
  )
  return definition?.name?.value
}

/**
 * `responses` に登録したクエリ/ミューテーション名に対して、実際のネットワーク通信を行わずに
 * 即座にレスポンスを返す urql の Exchange を作成する。
 * 未登録のクエリ名の場合は `data: undefined` を返す（未モックであることが分かるようにするため）。
 */
export const createMockExchange = (responses: MockQueryResponses): Exchange => {
  return () => (ops$) =>
    pipe(
      ops$,
      map((operation) => {
        const operationName = getOperationName(operation.query)
        const response = operationName ? responses[operationName] : undefined
        const isMockError = response instanceof MockGraphQLError

        return {
          operation,
          data: isMockError ? undefined : response,
          error: isMockError
            ? new CombinedError({ graphQLErrors: [response.message] })
            : undefined,
          extensions: undefined,
          hasNext: false,
          stale: false,
        }
      }),
    )
}

/**
 * `responses` をモックした GraphQL レスポンスとして返す urql Client を生成する。
 * テストでは `urql` の `Provider` にこの Client を渡してコンポーネントをレンダリングする。
 *
 * @example
 * const client = createMockClient({ SomeQuery: { __typename: 'Query' } })
 * render(
 *   <Provider value={client}>
 *     <YourComponent />
 *   </Provider>,
 * )
 */
export const createMockClient = (responses: MockQueryResponses): Client => {
  return new Client({
    url: 'http://mock.test/graphql',
    exchanges: [createMockExchange(responses)],
  })
}

/** 記録された1件の GraphQL 操作 */
export type RecordedOperation = {
  /** クエリ/ミューテーション名 */
  name: string
  variables: Record<string, unknown>
}

/**
 * `createMockClient` と同じレスポンスを返しつつ、送信された操作名と変数を記録する Client を生成する。
 *
 * 画面の入力内容がミューテーションの変数へ正しく組み立てられているかを検証したいときに使う。
 * `operations` は呼び出し順に追記される。urql が query の破棄時に流す `teardown` は
 * 送信された操作ではないため記録しない（インデックス指定のアサーションがずれないようにする）。
 *
 * @example
 * const { client, operations } = createRecordingClient({ AddParameter: { addParameter: { id: '1' } } })
 * // ...操作後
 * expect(operations[0].variables).toEqual({ ... })
 */
export const createRecordingClient = (
  responses: MockQueryResponses,
): { client: Client; operations: RecordedOperation[] } => {
  const operations: RecordedOperation[] = []

  const respond = createMockExchange(responses)

  const recordingExchange: Exchange = (input) => (ops$) =>
    respond(input)(
      pipe(
        ops$,
        tap((operation) => {
          if (operation.kind === 'teardown') {
            return
          }
          operations.push({
            name: getOperationName(operation.query) ?? '',
            variables: (operation.variables ?? {}) as Record<string, unknown>,
          })
        }),
      ),
    )

  return {
    client: new Client({ url: 'http://mock.test/graphql', exchanges: [recordingExchange] }),
    operations,
  }
}

/** `createHandlerClient` のハンドラが返す結果。`error` を指定するとデータの代わりにエラーを返す */
export type MockHandlerResult = { data?: unknown; error?: CombinedError }

/**
 * オペレーションごとに結果をコードで決められる urql Client を生成する。
 *
 * `createMockClient` は名前ごとの固定レスポンスしか返せず、常に同期的に解決する。
 * 次のようなテストで使う。
 * - 呼び出し回数や変数に応じて結果を変えたい（再取得だけ失敗させる、id ごとに返す Trial を変える）
 * - `delayMs` を指定して非同期に解決させ、`fetching` 状態を描画させたい
 */
export const createHandlerClient = (
  handler: (operation: Operation, name: string | undefined) => MockHandlerResult,
  { delayMs }: { delayMs?: number } = {},
): Client => {
  const exchange: Exchange = () => (ops$) => {
    const results$ = pipe(
      ops$,
      map((operation) => {
        const { data, error } = handler(operation, getOperationName(operation.query))
        return {
          operation,
          data: error ? undefined : data,
          error,
          extensions: undefined,
          hasNext: false,
          stale: false,
        }
      }),
    )
    return delayMs === undefined ? results$ : pipe(results$, delay(delayMs))
  }
  return new Client({ url: 'http://mock.test/graphql', exchanges: [exchange] })
}
