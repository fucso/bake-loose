// prepare.sh が毎回上書きする。シナリオの前提データを backend の GraphQL に直接投入する関数。
// PR で API が変わっていたら、scripts/schema.sh の出力に合わせてシナリオ内で gql() を直接呼ぶ。
import type { APIRequestContext } from "@playwright/test"
import { gql } from "./helpers.ts"

/** 日時は "2026-12-15T09:00:00+09:00" のように、オフセット付きの ISO 8601 で渡す */
type DateTime = string

/** パラメーターの内容。backend の ParameterContent（JSON）そのまま */
type ParameterContent =
  | { type: "key_value"; key: string; value: { type: "quantity"; amount: number; unit: string } | { type: "text"; value: string } }
  | { type: "duration"; duration: { value: number; unit: "day" | "hour" | "minute" | "second" }; note: string }
  | { type: "time_marker"; at: { value: number; unit: "day" | "hour" | "minute" | "second" }; note: string }
  | { type: "text"; value: string }

export const createProject = async (request: APIRequestContext, name: string) =>
  (await gql<{ createProject: { id: string } }>(request,
    `mutation($input: CreateProjectInput!) { createProject(input: $input) { id } }`,
    { input: { name } })).createProject.id

export const createTrial = async (
  request: APIRequestContext, projectId: string, input: { name?: string; memo?: string } = {},
) =>
  (await gql<{ createTrial: { id: string } }>(request,
    `mutation($input: CreateTrialInput!) { createTrial(input: $input) { id } }`,
    { input: { projectId, ...input } })).createTrial.id

/** startedAt を省くと「未着手」の工程になる */
export const addStep = async (
  request: APIRequestContext, trialId: string, name: string, startedAt?: DateTime,
) =>
  (await gql<{ addStep: { id: string } }>(request,
    `mutation($t: ID!, $input: AddStepInput!) { addStep(trialId: $t, input: $input) { id } }`,
    { t: trialId, input: { name, startedAt } })).addStep.id

export const completeStep = (
  request: APIRequestContext, trialId: string, stepId: string, completedAt: DateTime,
) =>
  gql(request,
    `mutation($t: ID!, $s: ID!, $at: DateTime!) { completeStep(trialId: $t, stepId: $s, completedAt: $at) { id } }`,
    { t: trialId, s: stepId, at: completedAt })

export const addParameter = (
  request: APIRequestContext, trialId: string, stepId: string, content: ParameterContent,
) =>
  gql(request,
    `mutation($t: ID!, $s: ID!, $c: JSON!) { addParameter(trialId: $t, stepId: $s, content: $c) { id } }`,
    { t: trialId, s: stepId, c: content })

export const completeTrial = (request: APIRequestContext, trialId: string, completedAt?: DateTime) =>
  gql(request, `mutation($id: ID!, $at: DateTime) { completeTrial(id: $id, completedAt: $at) { id } }`,
    { id: trialId, at: completedAt })
