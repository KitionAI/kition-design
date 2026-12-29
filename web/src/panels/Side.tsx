/** The left side: what can be done, by name, and the panel of the one that is open. */
import type { ReactNode } from 'react'
import { Panel, useUi, type IconComponent } from '@kition/base/editor'
import { ImageIcon, LayersIcon, LayoutTemplateIcon, PaletteIcon, ShapesIcon, SparklesIcon, TypeIcon } from '@kition/tessera/icons/react'
import { canAsk } from '../make/ask'
import { useDesign, useView } from '../openDesign'
import { SIDES, type Side as SideName } from '../view/view'
import { AddPictures, AddThings, AddWords } from './Add'
import { Layers } from './Layers'
import { MadeDesigns, MakeBox } from './Make'
import { ReadyDesigns } from './Ready'
import { Style } from './Style'
import { usePut } from './usePut'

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

function MakePanel() {
  const { put } = usePut()
  return (
    <>
      <MakeBox />
      <MadeDesigns onPick={put} chosen={null} />
    </>
  )
}

function ReadyPanel() {
  return <ReadyDesigns onPick={usePut().put} />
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
