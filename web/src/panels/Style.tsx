/** The page another way: its words arranged differently, or in other colors. */
import { useEffect, useMemo, useState } from 'react'
import { PanelSection } from '@kition/base/editor'
import { arrangementOf, arrangementsFor } from '../make/kinds'
import { brandOf, keeping, leading, lookNow, readPage, wearing, type Read } from '../make/place'
import { LOOKS, PAINTS, type Look } from '../make/looks'
import { variations } from '../make/vary'
import type { Plan } from '../make/plan'
import { useDesign, useView } from '../openDesign'
import { activePage } from '../view/add'
import { DraftCard } from './DraftCard'
import { usePut } from './usePut'

/** What a page says now; asked again after every change. */
function useRead(): { read: Read | null; look: Look } | null {
  const openDesign = useDesign()
  const { change, design } = openDesign
  const id = useView((now) => now.page)
  const [known, setKnown] = useState<{ read: Read | null; look: Look } | null>(null)
  useEffect(() => {
    const active = activePage(openDesign)
    if (!active) return
    let stale = false
    void readPage(openDesign, leading(openDesign, active)).then((read) => !stale && setKnown({ read, look: lookNow(openDesign, read?.texts ?? []) }))
    return () => {
      stale = true
    }
    // What is asked depends on the design as it is and on the page.
  }, [change, design, id])
  return known
}

export function Style() {
  const openDesign = useDesign()
  const { design, language, run, t } = openDesign
  const { rearrange } = usePut()
  const known = useRead()
  const active = activePage(openDesign)
  const page = active ? leading(openDesign, active) : undefined
  const { read, look } = known ?? {}
  // The same words and colors give the same cards, whatever else was changed.
  const colors = brandOf(design)
  const told = JSON.stringify([read?.words, read?.kind, read?.picture, look, colors, page?.size])
  const plans = useMemo((): Plan[] => {
    if (!read || !look || !page) return []
    const base = { kind: read.kind, words: read.words, look, size: page.size, ...(read.picture ? { picture: read.picture } : {}) }
    const own = read.kind === 'logo' ? variations({ ...base, about: read.words.subtitle ?? '' }, 0, 10) : arrangementsFor(read.kind, read.words, read.picture !== undefined).map(({ id }): Plan => ({ ...base, arrangement: id }))
    return own.map((plan) => keeping(plan, colors))
  }, [told])
  if (!page) return null
  return (
    <>
      <PanelSection id="panel:arrangement" title={t('style.arrange')} testId="design-arrangements">
        <p className="design-note">{t(known && !read ? 'style.empty' : 'style.arrange.hint')}</p>
        <div className="design-drafts">
          {plans.map((plan) => (
            <DraftCard key={`${plan.arrangement} ${plan.mark ?? ''}`} plan={plan} name={arrangementOf(plan.arrangement)?.name[language] ?? ''} onPick={() => rearrange(plan, page)} testId="design-arrangement" />
          ))}
        </div>
      </PanelSection>
      <PanelSection id="panel:palette" title={t('style.colors')} testId="design-looks">
        <div className="design-looks">
          {LOOKS.map((one) => {
            const worn = look?.id === one.id && JSON.stringify(colors) === JSON.stringify(one.colors)
            const { command, params } = wearing(page, one, language)
            return (
              <button key={one.id} type="button" className="design-look" aria-pressed={worn} onClick={() => void run(command, params)} data-testid={`design-look-${one.id}`}>
                <span className="design-look-colors" aria-hidden>
                  {PAINTS.map((paint) => (
                    <span key={paint} style={{ background: one.colors[paint] }} />
                  ))}
                </span>
                {one.name[language]}
              </button>
            )
          })}
        </div>
      </PanelSection>
    </>
  )
}
