import { CombinedError, Client, type Exchange, type Operation } from 'urql'
import { Kind, type DocumentNode, type OperationDefinitionNode } from 'graphql'
import { delay, map, pipe, tap } from 'wonka'

// レスポンスとして登録すると、データの代わりに GraphQL エラー（`CombinedError`）を返す
export class MockGraphQLError {
  constructor(
    public message: string,
    public code?: string,
  ) {}
}

export type MockQueryResponses = Record<string, unknown | MockGraphQLError>

const getOperationName = (query: DocumentNode): string | undefined => {
  const definition = query.definitions.find(
    (def): def is OperationDefinitionNode => def.kind === Kind.OPERATION_DEFINITION,
  )
  return definition?.name?.value
}

// 未登録のクエリ名は `data: undefined` を返す（未モックであることが分かるようにするため）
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
            ? new CombinedError({ graphQLErrors: [
                response.code
                  ? { message: response.message, extensions: { code: response.code } }
                  : response.message,
              ] })
            : undefined,
          extensions: undefined,
          hasNext: false,
          stale: false,
        }
      }),
    )
}

export const createMockClient = (responses: MockQueryResponses): Client => {
  return new Client({
    url: 'http://mock.test/graphql',
    exchanges: [createMockExchange(responses)],
  })
}

export type RecordedOperation = {
  name: string
  variables: Record<string, unknown>
}

// urql が query の破棄時に流す `teardown` は送信された操作ではないため記録しない（インデックス指定がずれないように）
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

export type MockHandlerResult = { data?: unknown; error?: CombinedError }

// `createMockClient` は固定レスポンスを同期的に返すのみ。呼び出しごとに結果を変えたい、`delayMs` で `fetching` を描画させたい場合に使う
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
