const HYPHENATED = "[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}"
// バックエンド（uuid クレートの parse_str）が受け付ける表記: ハイフン区切り・ハイフンなし・
// 波括弧つき・`urn:uuid:` つき（urn の接頭辞は小文字のみ）。それ以外は UUID として扱わない
const UUID_FORMS = [
  new RegExp(`^(${HYPHENATED})$`),
  new RegExp(`^\\{(${HYPHENATED})\\}$`),
  new RegExp(`^urn:uuid:(${HYPHENATED})$`),
]
const SIMPLE_UUID = /^[0-9a-fA-F]{32}$/

export const normalizeTrialId = (raw: string | undefined): string | null => {
  if (raw === undefined) {
    return null
  }
  if (SIMPLE_UUID.test(raw)) {
    const h = raw.toLowerCase()
    return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`
  }
  for (const form of UUID_FORMS) {
    const match = form.exec(raw)
    if (match) {
      return match[1].toLowerCase()
    }
  }
  return null
}
