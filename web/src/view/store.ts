/** A value outside React that components read a part of, so a change draws only what shows it. */
import { useSyncExternalStore } from 'react'

export type Store<T> = {
  get: () => T
  set: (change: Partial<T> | ((value: T) => Partial<T>)) => void
  subscribe: (listener: () => void) => () => void
}

/** `kept` may put a value right before it is taken. */
export function createStore<T extends object>(initial: T, kept: (value: T) => T = (value) => value): Store<T> {
  let value = initial
  const listeners = new Set<() => void>()
  return {
    get: () => value,
    set: (change) => {
      const next = kept({ ...value, ...(typeof change === 'function' ? change(value) : change) })
      if ((Object.keys(next) as (keyof T)[]).every((key) => Object.is(next[key], value[key]))) return
      value = next
      for (const listener of [...listeners]) listener()
    },
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  }
}

/** The part of the store `pick` names. It must be the same object while it has not changed. */
export function useStore<T, R>(store: Store<T>, pick: (value: T) => R): R {
  return useSyncExternalStore(store.subscribe, () => pick(store.get()))
}
