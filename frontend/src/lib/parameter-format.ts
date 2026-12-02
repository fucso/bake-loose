import type {
  DurationUnit,
  DurationValue,
  Parameter,
  ParameterType,
  ParameterValue,
} from "@/lib/trial"

/** 表示用に整形した Parameter */
type FormattedParameter = {
  /** 値の意味を示すラベル。自由記述のようにラベルを持たない種別では null */
  label: string | null
  /** 表示する値 */
  value: string
}

const DURATION_UNIT_LABELS: Record<DurationUnit, string> = {
  day: "日",
  hour: "時間",
  minute: "分",
  second: "秒",
}

/**
 * 種別の表示名。
 *
 * 入力時の種別選択と、ラベル（note）が空の場合の代替ラベルの両方で使う。
 * 同じ種別が入力画面と一覧表示で違う呼び名にならないよう、定義をここに集約する。
 */
const PARAMETER_TYPE_LABELS: Record<ParameterType, string> = {
  KEY_VALUE: "項目と値",
  DURATION: "経過時間",
  TIME_MARKER: "時間マーカー",
  TEXT: "自由記述",
}

// バックエンドが単位を追加した場合に備え、未知の単位は値をそのまま表示する
const formatDurationValue = (duration: DurationValue): string =>
  `${duration.value}${DURATION_UNIT_LABELS[duration.unit] ?? duration.unit}`

/**
 * 型で網羅しているはずの分岐に未知の値が来た場合のフォールバック。
 *
 * `content` はバックエンドから JSON スカラーとして届くため、バックエンドに種別が
 * 追加されるとフロントの型より先に未知の値が流れてくる。その場合でも画面全体を
 * 落とさず、記録された内容だけは読める状態を保つ。
 */
const fallbackValue = (content: unknown): string => JSON.stringify(content) ?? ""

/** 「大さじ1」のように数値の前に置く単位。それ以外は「300g」のように後ろに置く */
const PREFIX_UNITS = ["大さじ", "小さじ"]

const formatQuantity = (amount: number, unit: string): string => {
  const formatted = amount.toLocaleString("ja-JP")
  return PREFIX_UNITS.includes(unit) ? `${unit}${formatted}` : `${formatted}${unit}`
}

const formatParameterValue = (value: ParameterValue): string => {
  switch (value.type) {
    case "text":
      return value.value
    case "quantity":
      return formatQuantity(value.amount, value.unit)
    default:
      return fallbackValue(value)
  }
}

/** note が空文字・空白のみの場合にフォールバックラベルを使う */
const toLabel = (note: string, fallback: string): string => (note.trim() === "" ? fallback : note)

/**
 * Parameter をラベルと値に整形する。
 *
 * 種別ごとに構造が異なる `content` を、タイムライン上で一様に並べられる
 * 「ラベル + 値」の形に正規化する。
 */
const formatParameter = (parameter: Parameter): FormattedParameter => {
  switch (parameter.parameterType) {
    case "KEY_VALUE":
      return {
        label: parameter.content.key,
        value: formatParameterValue(parameter.content.value),
      }
    case "DURATION":
      return {
        label: toLabel(parameter.content.note, PARAMETER_TYPE_LABELS.DURATION),
        value: formatDurationValue(parameter.content.duration),
      }
    case "TIME_MARKER":
      return {
        label: toLabel(parameter.content.note, PARAMETER_TYPE_LABELS.TIME_MARKER),
        value: `${formatDurationValue(parameter.content.at)}時点`,
      }
    case "TEXT":
      return { label: null, value: parameter.content.value }
    default:
      return { label: null, value: fallbackValue((parameter as Parameter).content) }
  }
}

export { DURATION_UNIT_LABELS, formatParameter, PARAMETER_TYPE_LABELS }
export type { FormattedParameter }
