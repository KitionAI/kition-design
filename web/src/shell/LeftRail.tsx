/**
 * The left rail (2.1 §2): the main menu button, then File and Assets (Tessera's vertical `Tabs`:
 * pressing the open panel's tab folds the panel) and Variables (a button after the tabs: it opens
 * the Local variables window, not a panel).
 */
import { useRef } from 'react'
import { BlocksIcon, FileIcon, PenToolIcon, StylesIcon, type IconComponent } from '@kition/tessera/icons/react'
import { Button, Tabs } from '@kition/tessera/ui'
import { useDesignKit } from '../kit/hooks'
import { dispatchUiRequests } from '../kit/requests'
import { MainMenu } from '../menus/MainMenu'
import type { LeftTab } from '../kit/types'

/** A rail item's face: its icon in a 36 x 28 box, its name under it. */
function RailFace({ icon: Icon, label }: { icon: IconComponent; label: string }) {
  return (
    <>
      <span className="design-rail-item-box">
        <Icon size={16} />
      </span>
      <span className="design-rail-item-label">{label}</span>
    </>
  )
}

export function LeftRail() {
  const { t, ui, readOnly } = useDesignKit()
  const logo = useRef<HTMLButtonElement>(null)
  const tabs: Array<{ key: LeftTab; label: string; icon: IconComponent }> = [
    { key: 'file', label: 'File', icon: FileIcon },
    { key: 'assets', label: 'Assets', icon: BlocksIcon },
  ]
  const open = ui.leftOpen ? ui.leftTab : null
  return (
    <>
      <Button ref={logo} size="2xs" variant="ghost" className="design-rail-logo" aria-label={t('Main menu')} aria-haspopup="menu" aria-expanded={ui.mainMenu} data-tip={t('Main menu')} data-testid="design-main-menu-button" onClick={() => ui.setMainMenu(!ui.mainMenu)}>
        <PenToolIcon size={18} />
      </Button>
      <span className="design-rail-divider" />
      <Tabs
        orientation="vertical"
        className="design-rail-tabs"
        label={t('Sidebar')}
        panelId="design-left-panel"
        items={tabs.filter(item => !readOnly || item.key === 'file').map((item) => ({
          key: item.key,
          label: <RailFace icon={item.icon} label={t(item.label)} />,
          text: t(item.label),
          testId: `design-rail-${item.key}`,
          data: { tip: t(item.label), 'design-prefer': open === item.key || undefined },
        }))}
        activeKey={open}
        onChange={(key) => {
          ui.setLeftTab(key === 'assets' ? 'assets' : 'file')
          ui.setLeftOpen(true)
        }}
        onReselect={() => ui.setLeftOpen(false)}
        extra={!readOnly &&
          <Button size="2xs" variant="ghost" className="design-rail-item" data-tip={t('Variables')} onClick={() => dispatchUiRequests([{ kind: 'variables', data: {} }])} data-testid="design-rail-variables">
            <RailFace icon={StylesIcon} label={t('Variables')} />
          </Button>
        }
      />
      {ui.mainMenu ? <MainMenu anchor={logo.current} onClose={() => ui.setMainMenu(false)} /> : null}
    </>
  )
}
