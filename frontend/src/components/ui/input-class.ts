/**
 * テキスト入力のスタイル。
 *
 * `Input` 以外の入力要素（`textarea` / `select`）にも同じ見た目を適用できるよう、
 * コンポーネントとは別のファイルでクラス名として公開する
 * （コンポーネントと同じファイルから定数を export すると Fast Refresh が効かなくなるため）。
 */
const inputClassName =
  "rounded-md border border-input bg-background px-3 py-1.5 text-sm outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 disabled:opacity-50"

export { inputClassName }
