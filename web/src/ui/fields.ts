/**
 * The editor's number fields are Tessera's `NumberField` (2.1 §7 `number_field*`). `fieldProps(value)`
 * is how they all sit in the panels (spread it on each): 24 px (`2xs`), Design's two decimals, a
 * scrub of one step per pixel that goes on past the screen's edge (Pointer Lock), the whole value
 * selected on focus, the editor's own tooltips (`data-tip`, so no native `title`), Design's field
 * math (`10+5`, `(2+3)*4`, `50%` of the value, `10x2`; with `relative`, `+10`, `*2`, `/2`, `x2`,
 * `÷2`), a suffix kept in the text (`22%`, `45°`), and the keyboard back to the editor after Enter
 * or Escape (`fieldDone`).
 *
 * `fieldActions` turns what the field reports (`onChange`, `onRelative`, `onCancel`) into the
 * editor's commits: a typed, stepped or relative value (`NumberEdit`), and a drag's previews as
 * one interaction (`FieldDrag`: one undo step; Escape cancels it).
 */
import type { KeyboardEvent } from 'react'
import { parseNumberExpression, type NumberFieldProps, type NumberFieldRelative } from '@kition/tessera/ui'
import { fieldDone } from '../kit/focus'
import { formatNumber, type NumberEdit } from './math'

/** A number field's keys stay its own, as they always did: Enter, Escape and the arrows never reach the editor's tools. */
function keepKeys(event: KeyboardEvent<HTMLInputElement>) {
  if (event.key === 'Enter' || event.key === 'Escape' || event.key === 'ArrowUp' || event.key === 'ArrowDown') event.stopPropagation()
}

type FieldLook = Pick<NumberFieldProps, 'size' | 'className' | 'value' | 'precision' | 'pixelsPerStep' | 'scrubLock' | 'selectOnFocus' | 'tooltip' | 'relative' | 'onDone' | 'onKeyDown' | 'format' | 'parse'>

/**
 * The props every number field of the editor takes, for a field showing `value`: `suffix` is kept
 * in the box's text (`22%`; typed with or without it), `precision` is the decimals it keeps (2).
 */
export function fieldProps(value: number | null, { suffix = '', precision = 2 }: { suffix?: string; precision?: number } = {}): FieldLook {
  return {
    size: '2xs',
    className: 'design-number',
    value,
    precision,
    pixelsPerStep: 1,
    scrubLock: true,
    selectOnFocus: true,
    tooltip: 'none',
    relative: true,
    onDone: fieldDone,
    onKeyDown: keepKeys,
    format: suffix ? (v) => `${formatNumber(v, precision)}${suffix}` : undefined,
    parse: (text) => parseNumberExpression(text, {}, { unit: suffix.trim() || undefined, base: value ?? undefined }),
  }
}

/** A text lead's tooltip (`X position` on `X`): the field's name, and the editor's tooltip on the lead. */
export function leadTip(tip: string): Pick<NumberFieldProps, 'name' | 'leadData'> {
  return { name: tip, leadData: { tip } }
}

/** An icon lead with its tooltip (`Rotation`): the icon, the field's name, and the editor's tooltip on the lead. */
export function iconLead(icon: NonNullable<NumberFieldProps['icon']>, tip: string): Pick<NumberFieldProps, 'icon' | 'label' | 'leadData'> {
  return { icon, label: tip, leadData: { tip } }
}

/** `onChange` for a field that only commits (no drag preview): `write` gets each final value. */
export function committed(write: (value: number) => void): NumberFieldProps['onChange'] {
  return (value, final) => {
    if (final) write(value)
  }
}

/** A drag of a field's lead as one interaction of the editor (one undo step). */
export type FieldDrag = {
  /** The drag began (start an interaction). */
  begin: () => void
  /**
   * The value under the drag; with `offset`, the drag's offset from where it began (a mixed
   * selection's scrub), which each layer adds to the value it had then.
   */
  move: (value: number, offset: boolean) => void
  /** The drag ended (commit), or Escape cancelled it. */
  end: (cancelled: boolean) => void
}

export type FieldActions = Required<Pick<NumberFieldProps, 'onChange' | 'onRelative' | 'onCancel'>>

/** The drag going on: a pointer drags one field at a time. */
let live: { drag: FieldDrag; last: number } | null = null

/**
 * A field's `onChange`, `onRelative` and `onCancel` (spread them on it): a final value, an arrow,
 * the wheel and a typed entry go to `commit` (a relative one on a mixed selection, `+10`, as an
 * edit of each layer's own value); a drag's previews go through `drag` (begun at the first, ended
 * by the final value), and Escape during the drag cancels it. Without `drag` a drag commits once,
 * at its end.
 */
export function fieldActions(commit: (edit: NumberEdit) => void, drag?: FieldDrag): FieldActions {
  const preview = (value: number, offset: boolean) => {
    if (!drag) return
    if (!live) {
      live = { drag, last: Number.NaN }
      drag.begin()
    }
    live.last = value
    live.drag.move(value, offset)
  }
  // The drag's final value: answers whether a drag was going on (then it is committed).
  const finish = (value: number, offset: boolean) => {
    const now = live
    live = null
    if (!now) return false
    if (value !== now.last) now.drag.move(value, offset)
    now.drag.end(false)
    return true
  }
  return {
    onChange: (value, final) => {
      if (!final) preview(value, false)
      else if (!finish(value, false)) commit({ kind: 'set', value })
    },
    onRelative: (edit: NumberFieldRelative, final) => {
      if (edit.source === 'scrub' && !final) preview(edit.operand, true)
      else if (edit.source !== 'scrub' || !finish(edit.operand, true)) commit({ kind: 'relative', apply: edit.apply, text: edit.text })
    },
    onCancel: () => {
      const now = live
      live = null
      now?.drag.end(true)
    },
  }
}
