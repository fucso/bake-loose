import type { ComponentProps } from "react"

import { inputClassName } from "@/components/ui/input-class"
import { cn } from "@/lib/utils"

const Input = ({ className, ...props }: ComponentProps<"input">) => {
  return <input data-slot="input" className={cn(inputClassName, className)} {...props} />
}

export { Input }
