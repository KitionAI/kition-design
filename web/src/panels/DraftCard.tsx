/** A design that is not made yet, drawn small: a press makes it. */
import { useEffect, useMemo, useRef, useState } from 'react'
import { Spinner } from '@kition/base/editor'
import type { Plan } from '../make/build'
import { keyOf, sizeOfPlan } from '../make/drafts'
import { useDesign } from '../openDesign'

/** Whether an element has come into view once. */
function useSeen(): [React.RefObject<HTMLButtonElement | null>, boolean] {
  const element = useRef<HTMLButtonElement>(null)
  const [seen, setSeen] = useState(false)
  useEffect(() => {
    if (!element.current || seen) return
    const observer = new IntersectionObserver((entries) => entries.some(({ isIntersecting }) => isIntersecting) && setSeen(true), { rootMargin: '200px' })
    observer.observe(element.current)
    return () => observer.disconnect()
  }, [seen])
  return [element, seen]
}

export function DraftCard({ plan, name, chosen = false, disabled = false, onPick, testId }: { plan: Plan; name: string; chosen?: boolean; disabled?: boolean; onPick: (plan: Plan) => void; testId: string }) {
  const { drafts, language } = useDesign()
  const [element, seen] = useSeen()
  const key = useMemo(() => keyOf(plan, language), [language, plan])
  const [, setDrawn] = useState(0)
  const url = drafts.get(key)
  useEffect(() => {
    if (!seen) return
    return drafts.want(key, plan, language, () => setDrawn((count) => count + 1))
  }, [drafts, key, language, plan, seen])
  const { width, height } = sizeOfPlan(plan)
  // One that could not be drawn is not offered.
  if (url === null) return null
  return (
    <button ref={element} type="button" className="design-draft" aria-label={name} title={name} aria-pressed={chosen} disabled={disabled} data-drawn={url !== undefined} onClick={() => onPick(plan)} data-testid={testId} style={{ aspectRatio: `${width} / ${height}` }}>
      {url ? <img src={url} alt="" draggable={false} /> : <Spinner size={16} />}
    </button>
  )
}
