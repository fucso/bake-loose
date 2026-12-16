import type { DurationUnit, Parameter, ParameterContent, ParameterType } from "@/lib/trial"

type ParameterValueKind = "text" | "quantity"

// 種別を切り替えても入力済みの値を失わないよう全種別の項目を保持する。
// 数値項目は入力途中の文字列（`"1."` など）を保てるよう string で持つ
type ParameterFormState = {
  parameterType: ParameterType
  key: string
  valueKind: ParameterValueKind
  keyValueText: string
  amount: string
  unit: string
  time: string
  timeUnit: DurationUnit
  note: string
  text: string
}

type BuildParameterContentResult =
  | { ok: true; content: ParameterContent }
  | { ok: false; message: string }

// 材料・配合の記録が最も多いため KEY_VALUE を先頭に置く
const PARAMETER_TYPES: ParameterType[] = ["KEY_VALUE", "DURATION", "TIME_MARKER", "TEXT"]

const DURATION_UNITS: DurationUnit[] = ["day", "hour", "minute", "second"]

const PARAMETER_VALUE_KINDS: ParameterValueKind[] = ["text", "quantity"]

// content は JSON スカラーで届くため、型の上では必須の値も欠けている可能性を考慮して判定する
const isKnownDurationUnit = (unit: string | undefined): boolean =>
  DURATION_UNITS.some((known) => known === unit)

// 未知の種別・単位が届いても、フォームに写すと別の値に見えて黙って変わるため編集対象から外す
const isEditableParameter = (parameter: Parameter): boolean => {
  switch (parameter.parameterType) {
    case "KEY_VALUE":
      return PARAMETER_VALUE_KINDS.some((kind) => kind === parameter.content.value?.type)
    case "DURATION":
      return isKnownDurationUnit(parameter.content.duration?.unit)
    case "TIME_MARKER":
      return isKnownDurationUnit(parameter.content.at?.unit)
    case "TEXT":
      return true
    default:
      return false
  }
}

const DEFAULT_DURATION_UNIT: DurationUnit = "minute"

const DEFAULT_VALUE_KIND: ParameterValueKind = "quantity"

const createEmptyFormState = (): ParameterFormState => ({
  parameterType: "KEY_VALUE",
  key: "",
  valueKind: DEFAULT_VALUE_KIND,
  keyValueText: "",
  amount: "",
  unit: "",
  time: "",
  timeUnit: DEFAULT_DURATION_UNIT,
  note: "",
  text: "",
})

// `String(number)` の指数表記（`1e-7`）は入力欄が受け付けないため、展開した 10 進表記にする
const toPlainDecimal = (value: number): string => {
  const text = String(value)
  const match = /^(-?)(\d+)(?:\.(\d+))?e([+-]\d+)$/.exec(text)
  if (!match) {
    return text
  }
  const [, sign, integerPart, fractionPart = "", exponent] = match
  const digits = integerPart + fractionPart
  const pointIndex = integerPart.length + Number(exponent)
  if (pointIndex <= 0) {
    return `${sign}0.${"0".repeat(-pointIndex)}${digits}`
  }
  if (pointIndex >= digits.length) {
    return `${sign}${digits}${"0".repeat(pointIndex - digits.length)}`
  }
  return `${sign}${digits.slice(0, pointIndex)}.${digits.slice(pointIndex)}`
}

// 未知の値は呼び出し漏れがあっても画面を落とさないよう空のフォームにフォールバックする
const toFormState = (parameter: Parameter): ParameterFormState => {
  const base = createEmptyFormState()

  switch (parameter.parameterType) {
    case "KEY_VALUE": {
      const { key, value } = parameter.content
      switch (value?.type) {
        case "quantity":
          return {
            ...base,
            parameterType: "KEY_VALUE",
            key,
            valueKind: "quantity",
            amount: toPlainDecimal(value.amount),
            unit: value.unit,
          }
        case "text":
          return {
            ...base,
            parameterType: "KEY_VALUE",
            key,
            valueKind: "text",
            keyValueText: value.value,
          }
        default:
          return base
      }
    }
    case "DURATION":
      return {
        ...base,
        parameterType: "DURATION",
        time: toPlainDecimal(parameter.content.duration.value),
        timeUnit: parameter.content.duration.unit,
        note: parameter.content.note,
      }
    case "TIME_MARKER":
      return {
        ...base,
        parameterType: "TIME_MARKER",
        time: toPlainDecimal(parameter.content.at.value),
        timeUnit: parameter.content.at.unit,
        note: parameter.content.note,
      }
    case "TEXT":
      return { ...base, parameterType: "TEXT", text: parameter.content.value }
    default:
      return base
  }
}

// 数値にできない入力は null（`Number("")` は 0 のため未入力と区別する）。
// - 全角数字は NFKC で半角にそろえる
// - 3 桁区切り（`1,000`）は取り除き、位置が不正な `1,5` は小数点の誤りの可能性があるため弾く
// - 16 進・2 進・指数表記は弾く（`1e-400` が 0 として送られるのを防ぐ）
const DECIMAL_PATTERN = /^[+-]?(\d+\.?\d*|\.\d+)$/
const GROUPED_DECIMAL_PATTERN = /^[+-]?\d{1,3}(,\d{3})+(\.\d*)?$/

const toNumber = (raw: string): number | null => {
  const normalized = raw.normalize("NFKC").trim()
  const ungrouped = GROUPED_DECIMAL_PATTERN.test(normalized)
    ? normalized.replace(/,/g, "")
    : normalized
  if (!DECIMAL_PATTERN.test(ungrouped)) {
    return null
  }
  const parsed = Number(ungrouped)
  return Number.isFinite(parsed) ? parsed : null
}

const buildKeyValue = (state: ParameterFormState): BuildParameterContentResult => {
  const key = state.key.trim()
  if (key === "") {
    return { ok: false, message: "項目名を入力してください" }
  }

  if (state.valueKind === "quantity") {
    // バックエンドと同じ条件（0 より大きい数値）を送信前に適用する
    const amount = toNumber(state.amount)
    if (amount === null || amount <= 0) {
      return { ok: false, message: "数量には0より大きい数値を入力してください" }
    }
    const unit = state.unit.trim()
    if (unit === "") {
      return { ok: false, message: "単位を入力してください" }
    }
    return { ok: true, content: { type: "key_value", key, value: { type: "quantity", amount, unit } } }
  }

  const value = state.keyValueText.trim()
  if (value === "") {
    return { ok: false, message: "値を入力してください" }
  }
  return { ok: true, content: { type: "key_value", key, value: { type: "text", value } } }
}

const buildTimed = (state: ParameterFormState): BuildParameterContentResult => {
  const isDuration = state.parameterType === "DURATION"

  // note は一覧のラベルになるため必須
  const note = state.note.trim()
  if (note === "") {
    return { ok: false, message: "内容を入力してください" }
  }

  // バックエンドと同じ条件（0 以上の数値）を送信前に適用する
  const value = toNumber(state.time)
  if (value === null || value < 0) {
    const label = isDuration ? "時間" : "経過時点"
    return { ok: false, message: `${label}には0以上の数値を入力してください` }
  }

  const duration = { value, unit: state.timeUnit }
  return isDuration
    ? { ok: true, content: { type: "duration", duration, note } }
    : { ok: true, content: { type: "time_marker", at: duration, note } }
}


const buildParameterContent = (state: ParameterFormState): BuildParameterContentResult => {
  switch (state.parameterType) {
    case "KEY_VALUE":
      return buildKeyValue(state)
    case "DURATION":
    case "TIME_MARKER":
      return buildTimed(state)
    case "TEXT": {
      const value = state.text.trim()
      if (value === "") {
        return { ok: false, message: "内容を入力してください" }
      }
      return { ok: true, content: { type: "text", value } }
    }
    default:
      return { ok: false, message: "種別を選択してください" }
  }
}

export {
  buildParameterContent,
  createEmptyFormState,
  DURATION_UNITS,
  isEditableParameter,
  PARAMETER_TYPES,
  toFormState,
}
export type { BuildParameterContentResult, ParameterFormState, ParameterValueKind }
