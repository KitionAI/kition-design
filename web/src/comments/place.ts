/**
 * Where New Comment goes when the selection names no layer (rule H2 of the comments by hand):
 * the person presses a place on the canvas (`askPlace`, answered by the comments layer's place
 * overlay; Escape cancels), or the place is the point a right-click on the empty canvas opened its
 * menu at (`setCommentPoint`, taken once by the next New Comment). Points are page coordinates,
 * as the engine's `comment.add` anchor takes them.
 */
import { useSyncExternalStore } from 'react'

export type PagePoint = { x: number; y: number }

let asking: ((at: PagePoint | null) => void) | null = null
const listeners = new Set<() => void>()
const changed = () => listeners.forEach((listener) => listener())

/** Asks the person to press a place; answers it, or null when they cancel. */
export function askPlace(): Promise<PagePoint | null> {
  asking?.(null)
  return new Promise((resolve) => {
    const answer = (at: PagePoint | null) => {
      if (asking !== answer) return
      asking = null
      changed()
      resolve(at)
    }
    asking = answer
    changed()
  })
}

/** Answers the open request (null cancels it). */
export function answerPlace(at: PagePoint | null) {
  asking?.(at)
}

/** Whether a place is being asked for. */
export function usePlaceAsked() {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    () => asking !== null,
  )
}

let point: PagePoint | null = null

/** The place of the next New Comment (a right-click's point on the empty canvas). */
export function setCommentPoint(at: PagePoint | null) {
  point = at
}

/** Takes the place `setCommentPoint` left, once. */
export function takeCommentPoint() {
  const at = point
  point = null
  return at
}
