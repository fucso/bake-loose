// GraphQL の enum は SCREAMING_SNAKE_CASE だが、content（JSON スカラー）内のタグはバックエンドの serde 表現のまま snake_case で返る
type TrialStatus = "IN_PROGRESS" | "COMPLETED"

type DurationUnit = "day" | "hour" | "minute" | "second"

type DurationValue = {
  value: number
  unit: DurationUnit
}

type ParameterValue =
  | { type: "text"; value: string }
  | { type: "quantity"; amount: number; unit: string }

type KeyValueContent = {
  type: "key_value"
  key: string
  value: ParameterValue
}

type DurationContent = {
  type: "duration"
  duration: DurationValue
  note: string
}

type TimeMarkerContent = {
  type: "time_marker"
  at: DurationValue
  note: string
}

type TextContent = {
  type: "text"
  value: string
}

type Parameter =
  | { id: string; parameterType: "KEY_VALUE"; content: KeyValueContent }
  | { id: string; parameterType: "DURATION"; content: DurationContent }
  | { id: string; parameterType: "TIME_MARKER"; content: TimeMarkerContent }
  | { id: string; parameterType: "TEXT"; content: TextContent }

type ParameterType = Parameter["parameterType"]

type ParameterContent = KeyValueContent | DurationContent | TimeMarkerContent | TextContent

type Image = {
  id: string
  url: string
}

type ImageTarget =
  | { kind: "trial"; trialId: string }
  | { kind: "step"; trialId: string; stepId: string }

type Step = {
  id: string
  name: string
  position: number
  startedAt: string | null
  completedAt: string | null
  isCompleted: boolean
  parameters: Parameter[]
  images: Image[]
}

type Trial = {
  id: string
  projectId: string
  name: string | null
  memo: string | null
  status: TrialStatus
  completedAt: string | null
  steps: Step[]
  images: Image[]
}

const FALLBACK_TRIAL_NAME = "名称未設定の試行"

// backend が 1 つの Trial・Step に受け付ける画像の上限
const MAX_IMAGES = 10

export { FALLBACK_TRIAL_NAME, MAX_IMAGES }
export type {
  DurationUnit,
  DurationValue,
  Image,
  ImageTarget,
  Parameter,
  ParameterContent,
  ParameterType,
  ParameterValue,
  Step,
  Trial,
  TrialStatus,
}
