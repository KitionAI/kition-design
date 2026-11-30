/**
 * Where the keyboard goes when a control lets go of it. The editor's keys (the
 * tools, the shortcuts, the commands) are kit-editor's frame's (`.kui-app`): they only run while
 * the focus is in it. A field's Enter or Escape, a closed popup, menu, palette, comment composer
 * or window, and a page just opened all used to leave the focus on the page's `<body>`, and then
 * no key worked until the canvas was clicked. Here the focus goes back to the frame instead, and
 * a key that still finds the focus on the body is given to the frame (`keyboardFallback`).
 */
import { useEffect } from 'react'

/** kit-editor's frame, which holds the keyboard when no control in it does. */
export function editorRoot(): HTMLElement | null {
  return document.querySelector<HTMLElement>('.kui-app')
}

/** Whether no element holds the keyboard (the page's body has it). */
export function keyboardLost() {
  const active = document.activeElement
  return !active || active === document.body || active === document.documentElement || !active.isConnected
}

/** Gives the keyboard to the editor's frame; answers whether it has it now. */
export function focusEditor() {
  const root = editorRoot()
  if (!root) return false
  root.focus({ preventScroll: true })
  return document.activeElement === root
}

/**
 * A field let go of the keyboard (Enter or Escape): the editor has it next, as a person expects of
 * a panel field. A field in a dialog only blurs, so the dialog's own keys stay its own.
 */
export function releaseField(field: HTMLElement) {
  if (field.closest('.design-dialog, .kui-dialog, [role="dialog"]') || !focusEditor()) field.blur()
}

/**
 * A Tessera field's `onDone` (Enter or Escape ended the typing): the focused field lets go of the
 * keyboard (`releaseField`). The field has dropped its draft by then, so the blur commits nothing.
 */
export function fieldDone() {
  const field = document.activeElement
  if (field instanceof HTMLElement) releaseField(field)
}

/**
 * Once the focus settled after something closed: when nothing has the keyboard, the editor gets
 * it. Later, not at once, so a control the closing opened (a dialog's field) keeps it; never while
 * the page is in the background (the host has the keyboard then).
 */
export function returnKeyboardLater() {
  window.setTimeout(() => {
    if (keyboardLost() && document.hasFocus()) focusEditor()
  }, 0)
}

/** For a popup, menu, palette or window: when it goes, the keyboard goes back to the editor. */
export function useKeyboardReturn() {
  useEffect(() => returnKeyboardLater, [])
}

/** `useKeyboardReturn` as an element, for a panel drawn inline (`<KeyboardReturn />` inside an `AnchoredPanel`). */
export function KeyboardReturn() {
  useKeyboardReturn()
  return null
}

/** What had the keyboard last outside a menu: what a menu gives it back to (`menuReturn`). */
let beforeMenu: Element | null = null
if (typeof document !== 'undefined') {
  document.addEventListener(
    'focusin',
    (event) => {
      if (event.target instanceof Element && !event.target.closest('[role="menu"]')) beforeMenu = event.target
    },
    true,
  )
}

/**
 * A Tessera menu's `returnFocus` (its `ContextMenu`, `MenuSelect`): as it closes with the keyboard
 * in it, the keyboard goes back to what had it before it opened, but when that was a button (the
 * one that opened it) or nothing, the editor takes it, so Space and Enter go to the canvas, not to
 * the button. A field a choice moved the keyboard to keeps it (Tessera gives nothing back then).
 */
export function menuReturn(): HTMLElement | null {
  const before = beforeMenu
  if (before instanceof HTMLElement && before.isConnected && !(before instanceof HTMLButtonElement) && before !== document.body && before !== document.documentElement) return before
  return editorRoot()
}

/** Whether the key being handled now is an Escape (set in the capture phase, cleared after the task). */
let escaping = false
if (typeof document !== 'undefined') {
  document.addEventListener(
    'keydown',
    (event) => {
      if (event.key !== 'Escape') return
      escaping = true
      window.setTimeout(() => {
        escaping = false
      }, 0)
    },
    true,
  )
}

/**
 * `menuReturn` for a menu whose Escape gives the keyboard back to the button that opened it (Dev
 * Mode's Status: a person reading the Inspect panel by keyboard goes on from there); a pick, a
 * press outside or Tab still give it to the editor.
 */
export function menuReturnEscapeTo(button: () => HTMLElement | null): () => HTMLElement | null {
  return () => {
    const own = button()
    return escaping && own?.isConnected ? own : menuReturn()
  }
}

/**
 * Whether a floating layer is open: one of Tessera's drawn at the end of the page (a menu, a panel,
 * a dialog: `kui-layer`) or one of the editor's own windows (`design-layer`). The editor's
 * whole-page Escapes (leave the focus view, close the compare view) leave Escape to it.
 */
export function layerOpen() {
  return document.querySelector('.kui-layer, .design-layer') !== null
}

/** Whether one of Tessera's layers drawn at the end of the page is open (a menu, a panel, a dialog). */
export function tesseraLayerOpen() {
  return document.querySelector('.kui-layer') !== null
}

/**
 * The safety net, for a document `keydown` listener in the capture phase, before any other: a key
 * pressed while the body has the keyboard gives the frame the keyboard and the key itself, once, so
 * a way of losing the focus nobody thought of never leaves the keys dead. Answers whether it
 * re-sent the key (the original is then stopped).
 */
export function keyboardFallback(event: KeyboardEvent) {
  if (event.defaultPrevented || event.isComposing || !keyboardLost()) return false
  if (event.target !== document.body && event.target !== document.documentElement) return false
  if (!focusEditor()) return false
  const root = editorRoot()
  if (!root) return false
  event.preventDefault()
  event.stopImmediatePropagation()
  const copy = new KeyboardEvent('keydown', {
    key: event.key,
    code: event.code,
    location: event.location,
    repeat: event.repeat,
    shiftKey: event.shiftKey,
    altKey: event.altKey,
    ctrlKey: event.ctrlKey,
    metaKey: event.metaKey,
    bubbles: true,
    cancelable: true,
    composed: true,
  })
  root.dispatchEvent(copy)
  return true
}

/**
 * When text editing on the canvas ends (Escape, a click elsewhere, an undo), kit-editor's hidden
 * text field keeps the keyboard, and its keys are text, never the tools' letters: T, R or V did
 * nothing until the canvas was clicked. The editor's frame takes the keyboard back then.
 */
export function useTextFieldReleased(takingText: boolean) {
  useEffect(() => {
    if (takingText) return
    const active = document.activeElement
    if (active instanceof HTMLElement && active.classList.contains('kui-text-sink')) focusEditor()
  }, [takingText])
}
