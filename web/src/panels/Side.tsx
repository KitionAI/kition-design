/** The left side: what can be done, by name, and the panel of the one that is open. */
import { useRef, type ReactNode } from 'react'
import { Panel, toast, useUi, type IconComponent } from '@kition/base/editor'
import { ImageIcon, LayersIcon, LayoutTemplateIcon, PaletteIcon, ShapesIcon, SparklesIcon, TypeIcon } from '@kition/tessera/icons/react'
import { canAsk } from '../make/ask'
import type { Plan } from '../make/build'
import { putPlan, roomFor } from '../make/place'
import { useDesign, useView } from '../openDesign'
import { SIDES, type Side as SideName } from '../view/view'
import { AddPictures, AddThings, AddWords } from './Add'
import { Layers } from './Layers'
import { MadeDesigns, MakeBox } from './Make'
import { ReadyDesigns } from './Ready'
import { Style } from './Style'

const ICONS: Readonly<Record<SideName, IconComponent>> = { ai: SparklesIcon, ready: LayoutTemplateIcon, style: PaletteIcon, words: TypeIcon, things: ShapesIcon, pictures: ImageIcon, layers: LayersIcon }

/** The names down the left edge; the one that is open is closed by another press. */
export function SideTabs() {
  const { host, view, t } = useDesign()
  const open = useView((now) => now.side)
  const ui = useUi()
  return (
    <nav className="design-tabs" aria-label={t('side.label')} data-testid="design-tabs">
      {SIDES.filter((side) => (side !== 'ai' || canAsk(host)) && !ui.state(`panel:side-${side}`).hidden).map((side) => {
        const Icon = ICONS[side]
        return (
          <button key={side} type="button" className="design-tab" aria-pressed={open === side} onClick={() => view.set({ side: open === side ? null : side })} data-kit-ui-id={`panel:side-${side}`} data-testid={`design-tab-${side}`}>
            <Icon size={20} />
            <span>{t(`side.${side}`)}</span>
          </button>
        )
      })}
    </nav>
  )
}

/** Puts a design where nothing is lost: on this page, or on a new one, which the person is told. */
export function usePutDesign(): (plan: Plan) => void {
  const openDesign = useDesign()
  const latest = useRef(openDesign)
  latest.current = openDesign
  const busy = useRef(false)
  return (plan) => {
    if (busy.current) return
    busy.current = true
    const now = latest.current
    const { language, t } = now
    void roomFor(now)
      .then(async (page) => {
        const put = await putPlan(now, plan, page, language, page?.name ?? t(`kind.${plan.kind}`))
        if (put && !page) toast.info(t('ready.newPage'))
      })
      .finally(() => {
        busy.current = false
      })
  }
}

function MakePanel() {
  const put = usePutDesign()
  return (
    <>
      <MakeBox />
      <MadeDesigns onPick={put} chosen={null} />
    </>
  )
}

function ReadyPanel() {
  return <ReadyDesigns onPick={usePutDesign()} />
}

export function Side({ menu }: { menu: () => ReactNode }) {
  const { t } = useDesign()
  const side = useView((now) => now.side)
  if (!side) return null
  if (side === 'layers') return <Layers menu={menu} />
  return (
    <Panel side="left" width={320} title={t(`side.${side}`)} testId={`design-side-${side}`} className="design-side">
      {side === 'ai' ? <MakePanel /> : side === 'ready' ? <ReadyPanel /> : side === 'style' ? <Style /> : side === 'words' ? <AddWords /> : side === 'things' ? <AddThings /> : <AddPictures />}
    </Panel>
  )
}
