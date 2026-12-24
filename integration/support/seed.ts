import type { APIRequestContext } from "@playwright/test"

import { signInWithGoogle, USERS } from "./auth.ts"
import { GRAPHQL_URL } from "./env.ts"

export const gql = async <T>(request: APIRequestContext, query: string, variables?: object): Promise<T> => {
  const { idToken } = await signInWithGoogle(USERS.main)
  const res = await request.post(GRAPHQL_URL, {
    headers: { authorization: `Bearer ${idToken}` },
    data: { query, variables },
  })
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

// 完了日時は固定値で渡す。サーバー時刻に依存する表示を撮影に持ち込まないため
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

const kv = (key: string, amount: number, unit: string) => ({
  type: "key_value",
  key,
  value: { type: "quantity", amount, unit },
})

/** 工程とパラメーターを持つ Trial を作る。completedAt を渡すと Trial まで完了にする */
export const seedTrial = async (
  request: APIRequestContext,
  projectId: string,
  input: { name: string; memo?: string; day: string; completedAt?: string },
) => {
  const trialId = await createTrial(request, projectId, { name: input.name, memo: input.memo })
  const mixing = await addStep(request, trialId, "計量・ミキシング", `${input.day}T09:00:00+09:00`)
  await addParameter(request, trialId, mixing, kv("強力粉", 300, "g"))
  await addParameter(request, trialId, mixing, kv("水", 204, "g"))
  await completeStep(request, trialId, mixing, `${input.day}T09:30:00+09:00`)
  const proofing = await addStep(request, trialId, "一次発酵", `${input.day}T09:30:00+09:00`)
  await addParameter(request, trialId, proofing, {
    type: "duration",
    duration: { value: 24, unit: "hour" },
    note: "低温発酵",
  })
  await addParameter(request, trialId, proofing, {
    type: "key_value",
    key: "発酵場所",
    value: { type: "text", value: "冷蔵庫" },
  })
  const baking = await addStep(request, trialId, "成形・焼成")
  if (input.completedAt) {
    await completeStep(request, trialId, proofing, input.completedAt)
    await completeStep(request, trialId, baking, input.completedAt)
    await completeTrial(request, trialId, input.completedAt)
  }
  return trialId
}
