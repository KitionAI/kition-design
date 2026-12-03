/**
 * The right panel's header (2.1 §3): the top bar (your avatar and the people menu, the Present
 * split button, Share) and the tab row (Design, Prototype). The zoom is the editor frame's, in the
 * status bar (KitCommon CM-S2). Kition has no online share here, so Share stays disabled and says so.
 */
import { useRef, useState } from 'react'
import { ChevronDownIcon, PlayIcon } from '@kition/tessera/icons/react'
import { Button, ContextMenu, IconButton, Tabs } from '@kition/tessera/ui'
import { useDesignKit } from '../kit/hooks'
import { dispatchUiRequests } from '../kit/requests'
import { menuRows } from '../ui/menuRows'
import { prettyShortcut, tip } from '../ui/shortcuts'
import { menuReturn } from '../kit/focus'

export function RightHeader() {
  const { t, ui } = useDesignKit()
  return (
    <>
      <TopBar />
      <div className="design-right-tabs">
        <Tabs
          size="2xs"
          className="design-tabs design-right-tabstrip"
          label={t('Properties')}
          items={(['design', 'prototype'] as const).map((tab) => ({ key: tab, label: t(tab === 'design' ? 'Design' : 'Prototype'), testId: `design-tab-${tab}` }))}
          activeKey={ui.rightTab}
          onChange={(tab) => ui.setRightTab(tab === 'prototype' ? 'prototype' : 'design')}
        />
      </div>
    </>
  )
}

export function TopBar() {
  const { t, run, editor, readOnly } = useDesignKit()
  const [people, setPeople] = useState(false)
  const [present, setPresent] = useState(false)
  const peopleButton = useRef<HTMLButtonElement>(null)
  const presentRef = useRef<HTMLDivElement>(null)
  const identity = editor.host.init.document.comments
  const name = identity?.name || identity?.me || ''
  const initial = name.trim().charAt(0).toUpperCase() || '?'
  return (
    <div className="design-right-top">
      <span className="design-avatar" aria-hidden="true">
        {initial}
      </span>
      <IconButton ref={peopleButton} icon={ChevronDownIcon} iconSize={10} label={t('People in this file')} tooltip="none" className="design-people-chevron" aria-expanded={people} onClick={() => setPeople((open) => !open)} data-testid="design-people" />
      {people ? (
        <ContextMenu
          anchor={peopleButton.current}
          align="end"
          offset={0}
          minWidth={220}
          portal
          returnFocus={menuReturn}
          onClose={() => setPeople(false)}
        >
          {menuRows([
            // Upstream's row for you: your name and a 16 px avatar at the right; then a note.
            { label: name ? t('{name} (you)', { name }) : t('You'), onSelect: () => undefined, art: <span className="design-avatar-small">{initial}</span> },
            { type: 'custom', render: () => <div className="design-menu-note design-r11">{t('Not in a live session')}</div> },
          ])}
        </ContextMenu>
      ) : null}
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
      {!readOnly && <Button variant="primary" size="sm" className="design-share" disabled aria-disabled="true" data-tip={t('share.disabled')} data-testid="design-share">
        {t('Share')}
      </Button>}
    </div>
  )
}
