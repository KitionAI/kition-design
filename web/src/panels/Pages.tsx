/** The strip of pages under the canvas: each small as it is drawn, a page of another size beside the one it follows. */
import { useState } from 'react'
import { IconButton, MenuButton, MenuItem, MenuSeparator, RenameField } from '@kition/base/editor'
import { EllipsisIcon, LinkIcon, PlusIcon, ScalingIcon, TrashIcon } from '@kition/tessera/icons/react'
import { PageArt } from '../canvas/PageArt'
import { pageOf, sizeName, type Page } from '../design/model'
import { activePage } from '../view/add'
import { useView, useDesign } from '../openDesign'

/** The longest side of a small page, in pixels. */
const SMALL = 56

export function Pages() {
  const openDesign = useDesign()
  const { design, view, readOnly, morePages, t } = openDesign
  useView((now) => now.page)
  const active = activePage(openDesign)
  return (
    <div className="design-pages" role="group" aria-label={t('panel.pages')} data-testid="design-pages">
      {design.pages.map((page, index) => (
        <PageCard key={page.id} page={page} index={index} active={page.id === active?.id} />
      ))}
      {readOnly || !morePages ? null : (
        <div className="design-pages-add">
          {active ? <IconButton icon={ScalingIcon} label={t('page.anotherSize')} onClick={() => view.set({ sizes: { kind: 'adapt', page: active.source ?? active.id } })} data-testid="design-pages-adapt" /> : null}
          <IconButton icon={PlusIcon} label={t('page.new')} onClick={() => view.set({ sizes: { kind: 'insert' } })} data-testid="design-pages-add" />
        </div>
      )}
    </div>
  )
}

function PageCard({ page, index, active }: { page: Page; index: number; active: boolean }) {
  const { design, view, run, readOnly, morePages, t } = useDesign()
  const [text, setText] = useState<string | null>(null)
  const scale = SMALL / Math.max(page.size.width, page.size.height)
  const source = pageOf(design, page.source ?? null)
  const duplicate = async () => {
    const answer = await run('edit.duplicate', { ids: [page.id] })
    const [id] = (answer?.ids ?? []) as string[]
    if (id) view.set({ page: id, selected: [], editing: null })
  }
  return (
    <div className="design-page-card" data-active={active} data-page={page.id}>
      <button type="button" className="design-page-thumb" aria-pressed={active} aria-label={`${page.name}, ${sizeName(page.size)}`} onClick={() => view.set({ page: page.id, selected: [], editing: null })} onDoubleClick={() => readOnly || setText(page.name)} data-testid="design-page-thumb">
        <PageArt page={page.id} size={page.size} width={Math.max(4, page.size.width * scale)} height={Math.max(4, page.size.height * scale)} />
      </button>
      <div className="design-page-words">
        {text === null ? (
          <span className="design-page-title">
            {source ? <LinkIcon size={12} aria-label={t('page.follows', { name: source.name })} /> : null} {page.name}
          </span>
        ) : (
          <RenameField
            value={text}
            label={t('name')}
            maxLength={200}
            onChange={setText}
            onDone={(commit) => {
              setText(null)
              if (commit && text.trim() && text.trim() !== page.name) void run('page.rename', { id: page.id, name: text.trim() })
            }}
            testId="design-page-rename"
          />
        )}
        <span className="design-page-size">{sizeName(page.size)}</span>
      </div>
      {readOnly ? null : (
        <MenuButton label={page.name} placement="auto" align="end" menuTestId="design-page-menu" trigger={({ open, toggle }) => <IconButton icon={EllipsisIcon} label={t('moreOf', { name: page.name })} size="xs" pressed={open} onClick={toggle} data-testid="design-page-more" />}>
          <MenuItem icon={ScalingIcon} label={t('page.anotherSize')} disabled={!morePages} onSelect={() => view.set({ sizes: { kind: 'adapt', page: page.source ?? page.id } })} />
          <MenuItem label={t('duplicate')} disabled={!morePages} onSelect={() => void duplicate()} testId="design-page-duplicate" />
          <MenuItem label={t('rename')} onSelect={() => setText(page.name)} testId="design-page-rename-row" />
          <MenuSeparator />
          <MenuItem label={t('page.before')} disabled={index === 0} onSelect={() => void run('page.move', { id: page.id, index: index - 1 })} testId="design-page-before" />
          <MenuItem label={t('page.after')} disabled={index === design.pages.length - 1} onSelect={() => void run('page.move', { id: page.id, index: index + 1 })} testId="design-page-after" />
          <MenuSeparator />
          <MenuItem icon={TrashIcon} label={t('delete')} tone="danger" onSelect={() => void run('edit.delete', { ids: [page.id] })} testId="design-page-delete" />
        </MenuButton>
      )}
    </div>
  )
}
