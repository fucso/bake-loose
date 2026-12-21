import { test as base } from "@playwright/test"

import { emulatorSession, installLogin } from "./auth.ts"

// すべてのシナリオを、エミュレーターのユーザーでログインした状態から始める
export const test = base.extend({
  context: async ({ context }, use) => {
    await installLogin(context, await emulatorSession())
    await use(context)
  },
})

export { expect } from "@playwright/test"
