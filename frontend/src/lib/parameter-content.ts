import type { DurationUnit, Parameter, ParameterContent, ParameterType } from "@/lib/trial"

/**
 * KeyValue の value の入力方式。`ParameterValue` のタグと対応する。
 *
 * バックエンドは更新時にこの区分も「種別」の一部として扱い、変更を拒否する
 * （`backend/src/domain/validators/trial/parameter_variant_validator.rs`）。
 */
type ParameterValueKind = "text" | "quantity"

/**
 * パラメーター入力フォームの状態。
 *
 * 種別を切り替えても入力済みの値を失わないよう、全種別の項目を1つの状態として保持する。
 * 数値項目は入力途中の文字列（`"1."`・空文字など）をそのまま保てるよう string で扱い、
 * 数値への変換と検証は `buildParameterContent` に集約する。
 */
type ParameterFormState = {
  parameterType: ParameterType
  /** KEY_VALUE: 項目名 */
  key: string
  /** KEY_VALUE: 値の入力方式 */
  valueKind: ParameterValueKind
  /** KEY_VALUE（text）: 値 */
  keyValueText: string
  /** KEY_VALUE（quantity）: 数量 */
  amount: string
  /** KEY_VALUE（quantity）: 単位 */
  unit: string
  /** DURATION / TIME_MARKER: 時間量 */
  time: string
  /** DURATION / TIME_MARKER: 時間量の単位 */
  timeUnit: DurationUnit
  /** DURATION / TIME_MARKER: 内容 */
  note: string
  /** TEXT: 自由記述 */
  text: string
}

/** 入力内容の組み立て結果。検証に失敗した場合は表示するメッセージを返す */
type BuildParameterContentResult =
  | { ok: true; content: ParameterContent }
  | { ok: false; message: string }

/** 種別選択の並び順。材料・配合の記録が最も多いため KEY_VALUE を先頭に置く */
const PARAMETER_TYPES: ParameterType[] = ["KEY_VALUE", "DURATION", "TIME_MARKER", "TEXT"]

/** 時間量の単位の選択肢 */
const DURATION_UNITS: DurationUnit[] = ["day", "hour", "minute", "second"]

const PARAMETER_VALUE_KINDS: ParameterValueKind[] = ["text", "quantity"]

// content は JSON スカラーで届くため、型の上では必須の値も欠けている可能性を考慮して判定する
const isKnownDurationUnit = (unit: string | undefined): boolean =>
  DURATION_UNITS.some((known) => known === unit)

/**
 * 入力フォームに写せる Parameter かどうか。
 *
 * `content` は JSON スカラーのため、バックエンドに種別・単位・値の種類が追加されると
 * フロントの型より先に未知の値が届きうる。未知の値は入力フォームに写せない
 * （単位の選択肢に無い値が別の単位に見え、保存すると黙って変わるか、バックエンドに弾かれる）ため、
 * 編集の対象から外す。
 */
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

/** 調理記録では分単位の指定が最も多いため初期値にする */
const DEFAULT_DURATION_UNIT: DurationUnit = "minute"

/** 材料の配合を数量で記録する用途が中心のため、KeyValue の初期値は数量にする */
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

/**
 * 指数表記を使わない 10 進表記の文字列にする。
 *
 * `String(number)` は極端に小さい・大きい値を `1e-7` のような指数表記にするが、
 * 入力欄は指数表記を受け付けないため、編集フォームの初期値は展開した表記で作る。
 */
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

/**
 * 既存パラメーターを編集フォームの初期状態に変換する。
 *
 * 未知の種別・値は `isEditableParameter` で編集対象から除外される想定だが、
 * 呼び出し漏れがあっても画面を落とさないよう空のフォームにフォールバックする。
 */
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

/**
 * 入力途中の文字列を数値に変換する。
 *
 * 空文字を `Number` は 0 と解釈するため、未入力と 0 の入力を区別できるよう
 * 数値として解釈できない場合は null を返す。NaN・Infinity も不正な値として扱う。
 *
 * - 日本語 IME のまま入力された全角数字・記号は NFKC で半角にそろえる
 * - 3 桁ごとの桁区切り（`1,000`）は受け付けて取り除く。区切りの位置が不正なもの（`1,5`）は
 *   小数点の誤りの可能性があるため弾く
 * - `Number` が受け付ける 16 進・2 進・指数表記は、入力欄が 10 進表記を前提にするため弾く
 *   （`1e-400` が 0 として送られるといった、入力と異なる値の送信を防ぐ）
 */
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
    // バックエンドは 0 以下・数値でない amount を拒否するため、送信前に同じ条件で弾く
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

/** DURATION / TIME_MARKER はどちらも「時間量 + 内容」の組で、検証内容も共通 */
const buildTimed = (state: ParameterFormState): BuildParameterContentResult => {
  const isDuration = state.parameterType === "DURATION"

  // note は一覧表示でのラベルになり、空だと種別名しか手掛かりが残らないため必須にする
  const note = state.note.trim()
  if (note === "") {
    return { ok: false, message: "内容を入力してください" }
  }

  // バックエンドは負の値・数値でない値を拒否するため、送信前に同じ条件で弾く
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

/**
 * フォームの入力内容を `ParameterContent`（mutation に渡す JSON）へ組み立てる。
 *
 * 検証はバックエンドのドメインバリデーション
 * （`backend/src/domain/validators/trial/parameter_validator.rs`）と同じ条件を
 * 入力時点で適用し、記録操作の途中で往復してから弾かれることを避ける。
 */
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
