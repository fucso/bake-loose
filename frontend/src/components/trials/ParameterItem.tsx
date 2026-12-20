import type { ReactNode } from "react"

import { formatParameter } from "@/lib/parameter-format"
import type { Parameter } from "@/lib/trial"

type ParameterItemProps = {
  parameter: Parameter
  /** 省略時は何も描画しない（記録操作を行えない場合に行の高さを変えないため） */
  actions?: ReactNode
}

const ParameterItem = ({ parameter, actions }: ParameterItemProps) => {
  const { label, value } = formatParameter(parameter)

  return (
    <li data-slot="parameter-item" className="flex items-start gap-2 py-1 text-sm">
      {label !== null && (
        <span className="max-w-[40%] shrink-0 break-words text-muted-foreground">{label}</span>
      )}
      <span className="min-w-0 flex-1 break-words">{value}</span>
      {actions}
    </li>
  )
}

export { ParameterItem }
export type { ParameterItemProps }
