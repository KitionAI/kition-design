/**
 * The right panel's header (2.1 §3): the tab row (Design, Prototype) with the Present split button
 * at its end. The zoom is the editor frame's, in the status bar (KitCommon CM-S2); comments, the
 * save state and Ask Agent are the frame's top bar. Kition shares a file itself and has no live
 * session, so there is no Share button and no people menu here.
 */
import { useRef, useState } from 'react'
import { ChevronDownIcon, PlayIcon } from '@kition/tessera/icons/react'
import { ContextMenu, IconButton, Tabs } from '@kition/tessera/ui'
import { useDesignKit } from '../kit/hooks'
import { dispatchUiRequests } from '../kit/requests'
import { menuRows } from '../ui/menuRows'
import { prettyShortcut, tip } from '../ui/shortcuts'
import { menuReturn } from '../kit/focus'

export function RightHeader() {
  const { t, ui } = useDesignKit()
  return (
    <div className="design-right-tabs">
      <Tabs
        size="2xs"
        className="design-tabs design-right-tabstrip"
        label={t('Properties')}
        items={(['design', 'prototype'] as const).map((tab) => ({ key: tab, label: t(tab === 'design' ? 'Design' : 'Prototype'), testId: `design-tab-${tab}` }))}
        activeKey={ui.rightTab}
        onChange={(tab) => ui.setRightTab(tab === 'prototype' ? 'prototype' : 'design')}
      />
      <PresentButton />
    </div>
  )
}

/** Present, and its menu of Present and Preview: in the tab row, and in a viewer's bar. */
export function PresentButton() {
  const { t, run } = useDesignKit()
  const [present, setPresent] = useState(false)
  const presentRef = useRef<HTMLDivElement>(null)
  return (
    <>
      <div ref={presentRef} className="design-present" data-open={present || undefined}>
        <IconButton icon={PlayIcon} iconSize={16} label={t('Present')} tooltip="none" className="design-present-play" data-tip={tip(t('Present'), 'Cmd+Alt+Enter')} onClick={() => dispatchUiRequests([{ kind: 'present', data: {} }])} data-testid="design-present" />
        <IconButton icon={ChevronDownIcon} iconSize={10} label={t('Present or preview')} tooltip="none" className="design-present-menu" aria-haspopup="menu" aria-expanded={present} data-tip={t('Present or preview')} onClick={() => setPresent((open) => !open)} data-testid="design-present-menu" />
      </div>
      {present ? (
        <ContextMenu
          anchor={presentRef.current}
          align="end"
          offset={0}
          minWidth={200}
          portal
          returnFocus={menuReturn}
          onClose={() => setPresent(false)}
        >
          {menuRows([
            { label: t('Present'), shortcut: prettyShortcut('Cmd+Alt+Enter'), onSelect: () => dispatchUiRequests([{ kind: 'present', data: {} }]) },
            { label: t('Preview'), onSelect: () => void run('proto.preview', {}) },
          ])}
        </ContextMenu>
      ) : null}
    </>
  )
}
