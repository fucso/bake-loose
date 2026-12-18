import type { APIRequestContext } from "@playwright/test"

import { GRAPHQL_URL } from "./env.ts"

/** backend の GraphQL を直接呼び、シナリオの前提データを投入する */
const gql = async <T>(request: APIRequestContext, query: string, variables?: object): Promise<T> => {
  const res = await request.post(GRAPHQL_URL, { data: { query, variables } })
  const json = await res.json()
  if (json.errors) throw new Error(JSON.stringify(json.errors))
  return json.data as T
}

export const createProject = async (request: APIRequestContext, name: string) =>
  (
    await gql<{ createProject: { id: string } }>(
      request,
      `mutation($input: CreateProjectInput!) { createProject(input: $input) { id } }`,
      { input: { name } },
    )
  ).createProject.id

export const createTrial = async (request: APIRequestContext, projectId: string, input: { name?: string } = {}) =>
  (
    await gql<{ createTrial: { id: string } }>(
      request,
      `mutation($input: CreateTrialInput!) { createTrial(input: $input) { id } }`,
      { input: { projectId, ...input } },
    )
  ).createTrial.id

/** 完了日時は固定値で渡す。サーバー時刻に依存する表示を撮影に持ち込まないため */
export const completeTrial = (request: APIRequestContext, trialId: string, completedAt: string) =>
  gql(request, `mutation($id: ID!, $at: DateTime) { completeTrial(id: $id, completedAt: $at) { id } }`, {
    id: trialId,
    at: completedAt,
  })
