/**
 * Values under the hand: a drag, a slider, a color that is being picked. Each takes the place of the one
 * before it in the design, so the whole of it is one step to undo and the page shows it as it will be.
 */
import type { KitLiveStep } from '@kition/base/editor'

export type Answer = Record<string, unknown>
type Runs = (command: string, params: Record<string, unknown>, step: KitLiveStep) => Promise<Answer | null>

export type Live = {
  /** The value now. While one is on its way only the newest of the others is sent. */
  put: (command: string, params: Record<string, unknown>) => void
  /** Waits for the last value. What its command answered, `null` when there was none or it was refused. */
  done: () => Promise<Answer | null>
  /** Gives it up: the design is as it was. */
  cancel: () => Promise<void>
}

export function startLive(run: Runs, takeBack: (step: KitLiveStep) => Promise<unknown>): Live {
  const step: KitLiveStep = { step: null }
  let next: [string, Record<string, unknown>] | null = null
  let last: Answer | null = null
  let running: Promise<void> | null = null
  const pump = async () => {
    while (next) {
      const [command, params] = next
      next = null
      last = await run(command, params, step)
    }
    running = null
  }
  return {
    put: (command, params) => {
      next = [command, params]
      running ??= pump()
    },
    done: async () => {
      await running
      return last
    },
    cancel: async () => {
      next = null
      await running
      if (step.step !== null) await takeBack(step)
    },
  }
}
