/** Puts designs on the pages from the panels, and never over what a person made without asking them. */
import { useRef } from 'react'
import { toast, useConfirm } from '@kition/base/editor'
import type { Plan } from '../make/plan'
import { arrange, madeOf, putPlan, roomFor, type Placed } from '../make/place'
import { memberName } from '../make/words'
import type { Page } from '../design/model'
import { useDesign, type OpenDesign } from '../openDesign'
import { activePage } from '../view/add'

/** Tells the person what is not as they may think: another page, words without room, a size that follows no more. */
export function sayPlaced({ isNew, leftOut, apart }: Placed, { language, t }: OpenDesign): void {
  if (isNew) toast.info(t('ready.newPage'))
  if (leftOut.length) toast.info(t('style.leftOut', { words: leftOut.map((member) => memberName(member, language)).join(language === 'zh' ? '、' : ', ') }))
  if (apart) toast.info(t('style.apart'))
}

/** Asks whether what is on the page may go, where a design cannot have another one. */
export function useGiveUp(): () => Promise<boolean> {
  const confirm = useConfirm()
  const { t } = useDesign()
  return () => confirm({ title: t('ready.replace.title'), message: t('ready.replace.message'), confirmLabel: t('ready.replace'), cancelLabel: t('cancel'), variant: 'danger', testId: 'design-replace' })
}

type Puts = {
  /** A new design: on this page, or on a new one. */
  put: (plan: Plan) => void
  /** What the page says, arranged another way. */
  rearrange: (plan: Plan, page: Page) => void
}

export function usePut(): Puts {
  const openDesign = useDesign()
  const latest = useRef(openDesign)
  latest.current = openDesign
  const giveUp = useGiveUp()
  const busy = useRef(false)
  const once = (work: () => Promise<Placed | null>) => {
    if (busy.current) return
    busy.current = true
    void work()
      .then((placed) => placed && sayPlaced(placed, latest.current))
      .finally(() => {
        busy.current = false
      })
  }
  // What goes is what `shown` has on the page, not what came to be there while the person was asked.
  const instead = async (plan: Plan, page: Page, { design: { revision } }: OpenDesign) => {
    if (!(await giveUp())) return null
    const now = latest.current
    if (now.design.revision === revision) return putPlan(now, plan, page, now.language, page.name, { instead: revision })
    toast.info(now.t('ready.replace.changed'))
    return null
  }
  return {
    put: (plan) =>
      once(async () => {
        const now = latest.current
        const [active, page] = [activePage(now), await roomFor(now)]
        if (!page && active && !now.morePages) return instead(plan, active, now)
        return putPlan(now, plan, page, now.language, page?.name ?? now.t(`kind.${plan.kind}`))
      }),
    rearrange: (plan, page) =>
      once(async () => {
        const now = latest.current
        const made = now.morePages ? null : await madeOf(now, page)
        return made && !made.composed ? instead(plan, page, now) : arrange(now, plan, page, now.language)
      }),
  }
}
