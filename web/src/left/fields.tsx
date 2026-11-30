/**
 * The left panel's fields: the search row under the Pages and Layers headers (`search_field`) and
 * the inline rename field of the file name, a style or variable folder (`rename_field`).
 */
import { useEffect, useRef, useState, type CSSProperties } from 'react'
import { SearchIcon } from '@kition/tessera/icons/react'
import { RenameField, TextInput } from '@kition/tessera/ui'
import { returnKeyboardLater } from '../kit/focus'

/**
 * The 32 px search row: a 24 px `field` box inset 12, a 12 px search glyph, a live filter. It takes
 * the keyboard when opened; Escape clears it and closes the row.
 */
export function SearchRow({ value, placeholder, onChange, onClose, testId }: { value: string; placeholder: string; onChange: (value: string) => void; onClose: () => void; testId?: string }) {
  const input = useRef<HTMLInputElement>(null)
  useEffect(() => {
    input.current?.focus()
  }, [])
  return (
    <div className="design-left-search">
      <TextInput
          ref={input}
          size="2xs"
          className="design-text"
          wrapperClassName="design-search design-left-search-field"
          prefix={<SearchIcon size={12} />}
          clearable
          value={value}
          placeholder={placeholder}
          aria-label={placeholder}
          spellCheck={false}
          autoComplete="off"
          data-testid={testId}
          onChange={(event) => onChange(event.target.value)}
          onFocus={(event) => event.currentTarget.select()}
          onKeyDown={(event) => {
            if (event.key === 'Escape') {
              event.preventDefault()
              event.stopPropagation()
              onChange('')
              onClose()
            }
          }}
        />
    </div>
  )
}

/**
 * A rename in place (`text_field_inline` while editing): Tessera's `RenameField` (the whole name
 * selected, Enter or a blur commits, Escape cancels, an input method keeps its Enter) in a box of
 * the row's geometry, the `panel` fill and a 1 px accent border 2 px around the text's box. A
 * change that is blank or the same name keeps none; when it ends with the keyboard in it, the
 * editor takes the keyboard back.
 */
export function RenameInput({
  value,
  label,
  onDone,
  style,
  bold,
  testId,
}: {
  value: string
  /** The field's accessible name. */
  label: string
  /** The name to keep (null: none). */
  onDone: (name: string | null) => void
  style: CSSProperties
  bold?: boolean
  testId?: string
}) {
  const [text, setText] = useState(value)
  const done = useRef(false)
  const finish = (commit: boolean) => {
    if (done.current) return
    done.current = true
    onDone(commit && text !== value && text.trim() !== '' ? text : null)
    // Enter or Escape: the field goes with the keyboard in it, which was left on the page's body
    // (the file name's rename); the editor takes it back. A blur elsewhere keeps it there.
    returnKeyboardLater()
  }
  return (
    <span className={`design-left-rename ${bold ? 'design-s11' : 'design-r11'}`} style={style}>
      <RenameField value={text} label={label} testId={testId} onChange={setText} onDone={(commit) => finish(commit)} />
    </span>
  )
}
