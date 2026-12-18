import type { APIRequestContext } from "@playwright/test"

import { GRAPHQL_URL } from "./env.ts"

/** backend の GraphQL を直接呼び、シナリオの前提データを投入する */
export const gql = async <T>(request: APIRequestContext, query: string, variables?: object): Promise<T> => {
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

export const createTrial = async (request: APIRequestContext, projectId: string, input: { name?: string; memo?: string } = {}) =>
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

export const addStep = async (request: APIRequestContext, trialId: string, name: string, startedAt?: string) =>
  (
    await gql<{ addStep: { id: string } }>(
      request,
      `mutation($t: ID!, $input: AddStepInput!) { addStep(trialId: $t, input: $input) { id } }`,
      { t: trialId, input: { name, startedAt } },
    )
  ).addStep.id

export const completeStep = (request: APIRequestContext, trialId: string, stepId: string, completedAt: string) =>
  gql(
    request,
    `mutation($t: ID!, $s: ID!, $at: DateTime) { completeStep(trialId: $t, stepId: $s, completedAt: $at) { id } }`,
    { t: trialId, s: stepId, at: completedAt },
  )

/** content は backend の ParameterContent の JSON 構造（type タグは snake_case） */
export const addParameter = (request: APIRequestContext, trialId: string, stepId: string, content: object) =>
  gql(
    request,
    `mutation($t: ID!, $s: ID!, $c: JSON!) { addParameter(trialId: $t, stepId: $s, content: $c) { id } }`,
    { t: trialId, s: stepId, c: content },
  )
