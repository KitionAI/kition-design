/**
 * Words written on the page itself. The engine draws them, as everywhere; a field nobody sees takes the
 * keys, the clipboard and what an input method composes, and lies where the caret is, so that its window
 * of candidates opens there.
 */
import { useEffect, useImperativeHandle, useLayoutEffect, useRef, useState, type KeyboardEvent, type Ref } from 'react'
import { isMac } from '@kition/base/editor'
import { useDetails, type Detail } from '../design/details'
import { usePageView } from '../design/pages'
import { carried, charsAt, common, painted, unitsAt, type Range } from '../design/ranges'
import type { Live } from '../view/live'
import { useStore, type Store } from '../view/store'
import { useDesign, useView } from '../openDesign'
import { pointOf, within, type Point } from './geometry'
import { boxesOf, caretAt, endOf, lineOf, nearestOn, placeUnder, wordAt, type TextLines } from './textLines'
import { placed, type Port, type Spot } from './viewport'

/** What the pointer does with the words; points are those of the page. */
export type TextHand = {
  press: (point: Point, extend: boolean) => void
  reach: (point: Point) => void
  /** Chooses the word there. */
  word: (point: Point) => void
}

/** Typing with no longer a pause than this is one step to undo. */
const PAUSE = 1_000
/** The design tells the first of a text's words: this many characters. */
const TOLD = 200

const sameRanges = (one: readonly Range[], other: readonly Range[]): boolean => JSON.stringify(one) === JSON.stringify(other)

export function TextEditing({ id, port, spot, hand }: { id: string; port: Store<Port>; spot: Spot; hand: Ref<TextHand> }) {
  const openDesign = useDesign()
  const latest = useRef(openDesign)
  latest.current = openDesign
  const { doc, change, views, view, design, t } = openDesign
  const seen = useStore(port, (now) => now)
  const place = usePageView(views, spot.id)?.frames[id]
  const range = useView((now) => now.range)
  const field = useRef<HTMLTextAreaElement>(null)
  const detail = useDetails([id])?.[0] ?? null
  const first = design.layers.get(id)?.text ?? ''
  /** The words as they are here, which may be ahead of the design's. */
  const words = useRef<{ text: string; ranges: Range[] } | null>([...first].length < TOLD ? { text: first, ranges: [] } : null)
  const told = useRef<Detail | null>(null)
  const burst = useRef<{ live: Live; timer: number } | null>(null)
  const composing = useRef(false)
  const goal = useRef<number | null>(null)
  const anchor = useRef(0)
  const [lines, setLines] = useState<TextLines | null>(null)

  const endBurst = () => {
    const ended = burst.current
    if (ended) window.clearTimeout(ended.timer)
    burst.current = null
    return ended?.live ?? null
  }

  /** Shows the characters from one place to another as chosen, the caret at the second. */
  const choose = (from: number, to: number) => {
    const input = field.current
    if (!input) return
    const [start, end] = [unitsAt(input.value, Math.min(from, to)), unitsAt(input.value, Math.max(from, to))]
    input.setSelectionRange(start, end, to < from ? 'backward' : 'forward')
    follow()
  }
  const follow = () => {
    const input = field.current
    if (!input) return
    const next = [charsAt(input.value, input.selectionStart), charsAt(input.value, input.selectionEnd)] as const
    const now = view.get().range
    if (next[0] !== now[0] || next[1] !== now[1]) view.set({ range: next })
  }

  // What the design has, unless it is behind what was typed since.
  useEffect(() => {
    if (!detail || detail === told.current) return
    told.current = detail
    const [text, ranges] = [detail.text ?? '', detail.ranges ?? []]
    const now = words.current
    const input = field.current
    if (now?.text === text) {
      if (sameRanges(now.ranges, ranges)) return
      // The look of a part was changed beside the canvas: what is typed next is another step.
      endBurst()
      words.current = { text, ranges }
      return
    }
    if (burst.current || composing.current) return
    words.current = { text, ranges }
    if (!input) return
    const [start, end] = view.get().range
    input.value = text
    input.setSelectionRange(unitsAt(text, start), unitsAt(text, end))
    follow()
  }, [detail])

  // Where the letters lie, after every change; only the newest answer counts.
  useEffect(() => {
    let stale = false
    void doc.invoke<string>('textLines', id).then(
      (answer) => !stale && setLines(JSON.parse(answer) as TextLines),
      () => undefined,
    )
    return () => {
      stale = true
    }
  }, [change, doc, id])

  useLayoutEffect(() => {
    const input = field.current
    if (!input) return
    const text = words.current?.text ?? ''
    const [start, end] = view.get().range
    input.value = text
    input.focus({ preventScroll: true })
    input.setSelectionRange(unitsAt(text, start), unitsAt(text, Math.min(end, text.length)))
    follow()
    return () => {
      // The last words are on their way; a text without any is not kept.
      const live = endBurst()
      const empty = words.current?.text === ''
      void (live?.done() ?? Promise.resolve(null)).then(() => {
        const { design: now, run } = latest.current
        if (empty && now.layers.has(id)) void run('edit.delete', { ids: [id] })
      })
    }
  }, [])

  const typed = () => {
    const [input, now] = [field.current, words.current]
    if (!input || !now || input.value === now.text) return
    const ranges = carried(now.ranges, now.text, input.value)
    words.current = { text: input.value, ranges }
    if (burst.current) window.clearTimeout(burst.current.timer)
    const live = burst.current?.live ?? latest.current.live()
    burst.current = { live, timer: window.setTimeout(() => void (composing.current || endBurst()), PAUSE) }
    live.put('text.set', { id, text: input.value, ranges: ranges.length ? ranges : null })
    goal.current = null
    follow()
  }

  const finish = () => {
    view.set({ editing: null })
    document.querySelector<HTMLElement>('.design-stage')?.focus({ preventScroll: true })
  }

  const history = async (command: 'edit.undo' | 'edit.redo') => {
    await endBurst()?.done()
    await latest.current.run(command, {})
  }

  const bold = () => {
    const [from, to] = view.get().range
    const now = words.current
    if (!now || !detail) return
    const weight = detail.drawn.fontWeight ?? 400
    endBurst()
    if (from === to) {
      void latest.current.run('text.set', { id, fontWeight: weight >= 600 ? 400 : 700 })
      return
    }
    const is = common(now.ranges, [from, to], 'fontWeight', weight)
    const ranges = painted(now.ranges, [from, to], { fontWeight: (is ?? 400) >= 600 ? 400 : 700 })
    words.current = { ...now, ranges }
    void latest.current.run('text.set', { id, ranges })
  }

  /** A key that goes by the lines as they are drawn, which the field does not know. */
  const go = (event: KeyboardEvent, line: (told: TextLines, at: number, text: readonly string[]) => number) => {
    const input = field.current
    if (!input || !lines) return
    event.preventDefault()
    const text = [...input.value]
    const [start, end] = [charsAt(input.value, input.selectionStart), charsAt(input.value, input.selectionEnd)]
    const backward = input.selectionDirection === 'backward'
    const [still, caret] = backward ? [end, start] : [start, end]
    const to = line(lines, caret, text)
    choose(event.shiftKey ? still : to, to)
  }

  const keyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    // An input method's own keys; WebKit sends the last of them once it has ended.
    if (composing.current || event.nativeEvent.isComposing || event.keyCode === 229) return
    const main = isMac() ? event.metaKey : event.ctrlKey
    const key = event.key
    const upDown = key === 'ArrowUp' ? -1 : key === 'ArrowDown' ? 1 : 0
    if (upDown && !event.altKey) {
      go(event, (now, at, text) => {
        if (main) return upDown < 0 ? 0 : text.length
        const [from, x] = [lineOf(now, at), goal.current ?? caretAt(now, at)?.x ?? 0]
        goal.current = x
        const to = from + upDown
        return to < 0 ? 0 : to >= now.lines.length ? text.length : nearestOn(now, to, x, text)
      })
      return
    }
    goal.current = null
    if (key === 'Home' || (main && isMac() && key === 'ArrowLeft')) go(event, (now, at) => (main && key === 'Home' ? 0 : (now.lines[lineOf(now, at)]?.start ?? 0)))
    else if (key === 'End' || (main && isMac() && key === 'ArrowRight')) go(event, (now, at, text) => (main && key === 'End' ? text.length : endOf(now, lineOf(now, at), text)))
    else if (key === 'Escape' || key === 'Tab' || (key === 'Enter' && main)) {
      event.preventDefault()
      event.stopPropagation()
      finish()
    } else if (main && !event.altKey && key.toLowerCase() === 'b' && !event.shiftKey) {
      event.preventDefault()
      bold()
    } else if (main && !event.altKey && key.toLowerCase() === 'z') {
      event.preventDefault()
      event.stopPropagation()
      void history(event.shiftKey ? 'edit.redo' : 'edit.undo')
    } else if (event.ctrlKey && !isMac() && key.toLowerCase() === 'y') {
      event.preventDefault()
      event.stopPropagation()
      void history('edit.redo')
    }
  }

  const under = (point: Point): number => (place && lines ? placeUnder(lines, within(place, point), [...(field.current?.value ?? '')]) : 0)
  useImperativeHandle(hand, () => ({
    press: (point, extend) => {
      const [at, [start, end]] = [under(point), view.get().range]
      goal.current = null
      anchor.current = extend ? (at < start ? end : start) : at
      field.current?.focus({ preventScroll: true })
      choose(anchor.current, at)
    },
    reach: (point) => choose(anchor.current, under(point)),
    word: (point) => choose(...wordAt(field.current?.value ?? '', under(point))),
  }))

  const box = place ? placed(seen, spot, place) : null
  const [from, to] = range
  const caret = lines ? caretAt(lines, field.current?.selectionDirection === 'backward' ? from : to) : null
  const at = box && caret ? pointOf(box, caret.x * seen.zoom, caret.y * seen.zoom) : { x: 0, y: 0 }
  return (
    <>
      <svg className="design-writing-marks" width={seen.width} height={seen.height} aria-hidden>
        {box && lines ? (
          <g transform={`matrix(${box.slice(0, 6).join(' ')}) scale(${seen.zoom})`}>
            {from < to ? boxesOf(lines, from, to).map((one) => <rect key={one.y} className="design-words-chosen" {...one} />) : null}
            {caret && from === to ? <rect key={`${from} ${change}`} className="design-caret" data-testid="design-caret" x={caret.x - 0.75 / seen.zoom} y={caret.y} width={1.5 / seen.zoom} height={caret.height} /> : null}
          </g>
        ) : null}
      </svg>
      <textarea
        ref={field}
        className="design-writing"
        data-testid="design-writing"
        aria-label={t('text.field')}
        style={{ left: at.x, top: at.y, height: Math.max(16, (caret?.height ?? 16) * seen.zoom) }}
        readOnly={!words.current}
        spellCheck={false}
        autoCapitalize="off"
        autoComplete="off"
        onInput={typed}
        onSelect={follow}
        onKeyDown={keyDown}
        onCompositionStart={() => {
          composing.current = true
        }}
        onCompositionEnd={() => {
          composing.current = false
          typed()
        }}
      />
    </>
  )
}
