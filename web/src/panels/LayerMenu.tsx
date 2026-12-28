/** The menu of the chosen layers, on the canvas and in their list; of the page when none is chosen. */
import { MenuItem, MenuSeparator, SubMenu } from '@kition/sdk/editor'
import { BringToFrontIcon, ClipboardPasteIcon, CopyIcon, GroupIcon, LockIcon, ScalingIcon, SendToBackIcon, TrashIcon, UngroupIcon } from '@kition/tessera/icons/react'
import { ALIGNMENTS, ORDERS, alignChosen, chosen, copyChosen, deleteChosen, distributeChosen, duplicateChosen, groupChosen, reorderChosen, selectAll, setChosen, ungroupChosen } from '../view/actions'
import { activePage } from '../view/add'
import { useVisual } from '../visual'

const ORDER_KEYS = { bringToFront: 'Cmd+Shift+]', bringForward: 'Cmd+]', sendBackward: 'Cmd+[', sendToBack: 'Cmd+Shift+[' } as const

export function LayerMenu({ onPaste }: { onPaste: () => void }) {
  const visual = useVisual()
  const { view, readOnly, t } = visual
  const layers = chosen(visual)
  const copy = () => {
    const text = copyChosen(visual)
    // The clipboard may be closed to the page: a paste then takes what was remembered here.
    if (text) void navigator.clipboard?.writeText(text).catch(() => undefined)
  }
  if (!layers.length) {
    const page = activePage(visual)
    return (
      <>
        {readOnly ? null : <MenuItem icon={ClipboardPasteIcon} label={t('paste')} shortcut="Cmd+V" onSelect={onPaste} testId="visual-menu-paste" />}
        <MenuItem label={t('selectAll')} shortcut="Cmd+A" onSelect={() => selectAll(visual)} />
        {readOnly || !page ? null : <MenuItem icon={ScalingIcon} label={t('page.anotherSize')} onSelect={() => view.set({ sizes: { kind: 'adapt', page: page.source ?? page.id } })} />}
      </>
    )
  }
  const locked = layers.every((layer) => layer.locked)
  if (readOnly) return <MenuItem icon={CopyIcon} label={t('copy')} shortcut="Cmd+C" onSelect={copy} />
  return (
    <>
      <MenuItem icon={CopyIcon} label={t('copy')} shortcut="Cmd+C" onSelect={copy} testId="visual-menu-copy" />
      <MenuItem icon={ClipboardPasteIcon} label={t('paste')} shortcut="Cmd+V" onSelect={onPaste} testId="visual-menu-paste" />
      <MenuItem label={t('duplicate')} shortcut="Cmd+D" onSelect={() => void duplicateChosen(visual)} testId="visual-menu-duplicate" />
      <MenuSeparator />
      {layers.length > 1 ? <MenuItem icon={GroupIcon} label={t('group')} shortcut="Cmd+G" onSelect={() => void groupChosen(visual)} testId="visual-menu-group" /> : null}
      {layers.some(({ kind }) => kind === 'group' || kind === 'frame') ? <MenuItem icon={UngroupIcon} label={t('ungroup')} shortcut="Cmd+Shift+G" onSelect={() => void ungroupChosen(visual)} testId="visual-menu-ungroup" /> : null}
      <SubMenu label={t('order')} path="order" testId="visual-menu-order">
        {ORDERS.map((order) => (
          <MenuItem key={order} {...(order === 'bringToFront' ? { icon: BringToFrontIcon } : order === 'sendToBack' ? { icon: SendToBackIcon } : {})} label={t(`arrange.${order}`)} shortcut={ORDER_KEYS[order]} onSelect={() => void reorderChosen(visual, order)} testId={`visual-menu-${order}`} />
        ))}
      </SubMenu>
      <SubMenu label={t('align')} path="align">
        {ALIGNMENTS.map(({ name }) => (
          <MenuItem key={name} label={t(`arrange.${name}`)} onSelect={() => void alignChosen(visual, name)} />
        ))}
        {layers.length > 2 ? (
          <>
            <MenuSeparator />
            <MenuItem label={t('arrange.distributeAcross')} onSelect={() => void distributeChosen(visual, 'horizontal')} />
            <MenuItem label={t('arrange.distributeDown')} onSelect={() => void distributeChosen(visual, 'vertical')} />
          </>
        ) : null}
      </SubMenu>
      <MenuSeparator />
      <MenuItem icon={LockIcon} label={t(locked ? 'layer.unlock' : 'layer.lock')} onSelect={() => void setChosen(visual, { locked: !locked })} testId="visual-menu-lock" />
      <MenuItem label={t(layers.every(({ hidden }) => hidden) ? 'layer.show' : 'layer.hide')} onSelect={() => void setChosen(visual, { hidden: !layers.every(({ hidden }) => hidden) })} />
      <MenuItem icon={TrashIcon} label={t('delete')} shortcut="Delete" tone="danger" disabled={locked} onSelect={() => void deleteChosen(visual)} testId="visual-menu-delete" />
    </>
  )
}
