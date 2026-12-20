// 閲覧端末のタイムゾーンに関わらず JST で表示する
const DATE_TIME_FORMATTER = new Intl.DateTimeFormat("ja-JP", {
  timeZone: "Asia/Tokyo",
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
})

// 解釈できない文字列は情報を失わないよう元の文字列を返す
const formatDateTime = (isoString: string): string => {
  const date = new Date(isoString)
  if (Number.isNaN(date.getTime())) {
    return isoString
  }
  return DATE_TIME_FORMATTER.format(date)
}

// バックエンドが日時を JST で扱うため、送信時もこのオフセットを付ける
const JST_OFFSET = "+09:00"

// `hourCycle: "h23"` は 0 時を `24` と表記する実装差を避けるために指定する
const DATE_TIME_LOCAL_FORMATTER = new Intl.DateTimeFormat("en-CA", {
  timeZone: "Asia/Tokyo",
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
})

// step 指定により秒・ミリ秒が付くことがある
const DATE_TIME_LOCAL_PATTERN = /^(\d{4}-\d{2}-\d{2}T\d{2}:\d{2})(:\d{2}(?:\.\d{1,3})?)?$/

const toDateTimeLocalValue = (isoString: string | null): string => {
  if (isoString === null) {
    return ""
  }

  const date = new Date(isoString)
  if (Number.isNaN(date.getTime())) {
    return ""
  }

  const parts = new Map(
    DATE_TIME_LOCAL_FORMATTER.formatToParts(date).map((part) => [part.type, part.value])
  )
  const [year, month, day, hour, minute] = (["year", "month", "day", "hour", "minute"] as const).map(
    (type) => parts.get(type)
  )
  // 指定した書式なら全パートが揃うが、欠けた値をそのまま入力欄へ流し込まないよう空欄にする
  if (!year || !month || !day || !hour || !minute) {
    return ""
  }

  return `${year}-${month}-${day}T${hour}:${minute}`
}

const fromDateTimeLocalValue = (value: string): string | null => {
  const matched = DATE_TIME_LOCAL_PATTERN.exec(value.trim())
  if (matched === null) {
    return null
  }
  return `${matched[1]}${matched[2] ?? ":00"}${JST_OFFSET}`
}

export { formatDateTime, fromDateTimeLocalValue, toDateTimeLocalValue }
