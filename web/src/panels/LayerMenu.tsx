/** The menu of the chosen layers, on the canvas and in their list; of the page when none is chosen. */
import { MenuItem, MenuSeparator, SubMenu } from '@kition/base/editor'
import { BringToFrontIcon, ClipboardPasteIcon, CopyIcon, GroupIcon, LockIcon, ScalingIcon, SendToBackIcon, TrashIcon, UngroupIcon } from '@kition/tessera/icons/react'
import { ALIGNMENTS, ORDERS, alignChosen, chosen, copyChosen, deleteChosen, distributeChosen, duplicateChosen, groupChosen, reorderChosen, selectAll, setChosen, ungroupChosen } from '../view/actions'
import { activePage } from '../view/add'
import { useDesign } from '../openDesign'

const ORDER_KEYS = { bringToFront: 'Cmd+Shift+]', bringForward: 'Cmd+]', sendBackward: 'Cmd+[', sendToBack: 'Cmd+Shift+[' } as const

export function LayerMenu({ onPaste }: { onPaste: () => void }) {
  const openDesign = useDesign()
  const { view, readOnly, t } = openDesign
  const layers = chosen(openDesign)
  const copy = () => {
    const text = copyChosen(openDesign)
    // The clipboard may be closed to the page: a paste then takes what was remembered here.
    if (text) void navigator.clipboard?.writeText(text).catch(() => undefined)
  }
  if (!layers.length) {
    const page = activePage(openDesign)
    return (
      <>
        {readOnly ? null : <MenuItem icon={ClipboardPasteIcon} label={t('paste')} shortcut="Cmd+V" onSelect={onPaste} testId="design-menu-paste" />}
        <MenuItem label={t('selectAll')} shortcut="Cmd+A" onSelect={() => selectAll(openDesign)} />
        {readOnly || !page ? null : <MenuItem icon={ScalingIcon} label={t('page.anotherSize')} onSelect={() => view.set({ sizes: { kind: 'adapt', page: page.source ?? page.id } })} />}
      </>
    )
  }
  const locked = layers.every((layer) => layer.locked)
  if (readOnly) return <MenuItem icon={CopyIcon} label={t('copy')} shortcut="Cmd+C" onSelect={copy} />
  return (
    <>
      <MenuItem icon={CopyIcon} label={t('copy')} shortcut="Cmd+C" onSelect={copy} testId="design-menu-copy" />
      <MenuItem icon={ClipboardPasteIcon} label={t('paste')} shortcut="Cmd+V" onSelect={onPaste} testId="design-menu-paste" />
      <MenuItem label={t('duplicate')} shortcut="Cmd+D" onSelect={() => void duplicateChosen(openDesign)} testId="design-menu-duplicate" />
      <MenuSeparator />
      {layers.length > 1 ? <MenuItem icon={GroupIcon} label={t('group')} shortcut="Cmd+G" onSelect={() => void groupChosen(openDesign)} testId="design-menu-group" /> : null}
      {layers.some(({ kind }) => kind === 'group' || kind === 'frame') ? <MenuItem icon={UngroupIcon} label={t('ungroup')} shortcut="Cmd+Shift+G" onSelect={() => void ungroupChosen(openDesign)} testId="design-menu-ungroup" /> : null}
      <SubMenu label={t('order')} path="order" testId="design-menu-order">
        {ORDERS.map((order) => (
          <MenuItem key={order} {...(order === 'bringToFront' ? { icon: BringToFrontIcon } : order === 'sendToBack' ? { icon: SendToBackIcon } : {})} label={t(`arrange.${order}`)} shortcut={ORDER_KEYS[order]} onSelect={() => void reorderChosen(openDesign, order)} testId={`design-menu-${order}`} />
        ))}
      </SubMenu>
      <SubMenu label={t('align')} path="align">
        {ALIGNMENTS.map(({ name }) => (
          <MenuItem key={name} label={t(`arrange.${name}`)} onSelect={() => void alignChosen(openDesign, name)} />
        ))}
        {layers.length > 2 ? (
          <>
            <MenuSeparator />
            <MenuItem label={t('arrange.distributeAcross')} onSelect={() => void distributeChosen(openDesign, 'horizontal')} />
            <MenuItem label={t('arrange.distributeDown')} onSelect={() => void distributeChosen(openDesign, 'vertical')} />
          </>
        ) : null}
      </SubMenu>
      <MenuSeparator />
      <MenuItem icon={LockIcon} label={t(locked ? 'layer.unlock' : 'layer.lock')} onSelect={() => void setChosen(openDesign, { locked: !locked })} testId="design-menu-lock" />
      <MenuItem label={t(layers.every(({ hidden }) => hidden) ? 'layer.show' : 'layer.hide')} onSelect={() => void setChosen(openDesign, { hidden: !layers.every(({ hidden }) => hidden) })} />
      <MenuItem icon={TrashIcon} label={t('delete')} shortcut="Delete" tone="danger" disabled={locked} onSelect={() => void deleteChosen(openDesign)} testId="design-menu-delete" />
    </>
  )
}
