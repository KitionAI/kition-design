/**
 * The left panel (2.2, `layers.rs` `left_panel`): a 40 px top row (Collapse panel; on the Assets tab
 * also its "Assets" title), then Pages and Layers (the File tab) or the Assets tab. It shows no
 * document name: the host's tab names the document and renames it. Its parts sit 6 px apart (the
 * item spacing).
 */
import { useLayoutEffect, useRef, useState } from 'react'
import { useDesignKit } from '../kit/hooks'
import { useUiRequest } from '../kit/requests'
import { PanelLeftIcon } from '@kition/tessera/icons/react'
import { IconButton } from '@kition/tessera/ui'
import { Assets } from './Assets'
import { Layers } from './Layers'
import { Pages } from './Pages'
import { setLeft, useLeft } from './store'
import './left.css'

/** The top row's height (`.design-left-top`). */
const TOP = 40

export function LeftPanel() {
  const designKit = useDesignKit()
  const { t, ui } = designKit
  const left = useLeft()
  const root = useRef<HTMLDivElement>(null)
  const [height, setHeight] = useState(800)
  useLayoutEffect(() => {
    const el = root.current
    if (!el) return undefined
    const observer = new ResizeObserver(() => setHeight(el.clientHeight))
    observer.observe(el)
    setHeight(el.clientHeight)
    return () => observer.disconnect()
  }, [])
  useUiRequest('panel.libraries', () => {
    ui.setLeftTab('assets')
    ui.setLeftOpen(true)
    setLeft({ libraries: true })
  })

  const assets = !designKit.readOnly && ui.leftTab === 'assets'
  // The room under the Pages header (and its search row) for the list, the splitter and the layers.
  const room = height - TOP - 6 - 40 - 6 - (left.pagesOpen && left.pageSearch ? 32 + 6 : 0)
  return (
    <div ref={root} className="design-left-panel" data-testid="design-left-panel">
      <div className="design-left-top" data-testid="design-left-top">
        {assets ? <span className="design-left-top-title design-s13">{t('Assets')}</span> : null}
        <IconButton size="2xs" icon={PanelLeftIcon} label={t('Collapse panel')} className="design-left-header-button" style={{ right: 12 }} data-tip={t('Collapse panel')} data-testid="design-left-collapse" onClick={() => ui.setLeftOpen(false)} tooltip="none" />
      </div>
      {assets ? (
        <Assets />
      ) : (
        <>
          <Pages room={room} />
          <Layers />
        </>
      )}
    </div>
  )
}
