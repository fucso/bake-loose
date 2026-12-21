import type { APIRequestContext } from "@playwright/test"

import { emulatorSession } from "./auth.ts"
import { GRAPHQL_URL } from "./env.ts"

const gql = async <T>(request: APIRequestContext, query: string, variables?: object): Promise<T> => {
  const { idToken } = await emulatorSession()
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

export const createTrial = async (request: APIRequestContext, projectId: string, input: { name?: string }) =>
  (
    await gql<{ createTrial: { id: string } }>(
      request,
      `mutation($input: CreateTrialInput!) { createTrial(input: $input) { id } }`,
      { input: { projectId, ...input } },
    )
  ).createTrial.id

export const completeTrial = (request: APIRequestContext, trialId: string) =>
  gql(request, `mutation($id: ID!) { completeTrial(id: $id) { id } }`, { id: trialId })
