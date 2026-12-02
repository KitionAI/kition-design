/**
 * The Pages section (2.2, `layers.rs` `pages`): the header (a toggle, Search pages, Add new page),
 * the search row, the page list (Tessera's ListBox: go to a page, rename by double-click or F2,
 * reorder by drag, dividers, the page context menu, layer drops), and the splitter that sizes the list.
 */
import { useRenameLease } from '../kit/leases'
import { useLayoutEffect, useRef, useState } from 'react'
import { useDesignKit, useQuery } from '../kit/hooks'
import { PlusIcon, SearchIcon } from '@kition/tessera/icons/react'
import { Button, IconButton, ListBox, toast, ContextMenu, type ListDropTarget, type ListHandle } from '@kition/tessera/ui'
import { ScrollBar } from '../ui/ScrollBar'
import { menuRows } from '../ui/menuRows'
import { SearchRow } from './fields'
import { rememberedPageView } from '../canvas/view'
import { devRefuses } from './dev'
import { setLeft, useLeft } from './store'
import { menuReturn } from '../kit/focus'

type PageRow = { id: number; name: string; current: boolean; divider: boolean }

const ROW = 32
const PITCH = 38

/** The list's height in `avail` below the Pages header: asked (40 % by default), at least three rows, leaving the layers their header and three rows. */
export function pagesListHeight(asked: number | null, avail: number) {
  const least = 3 * ROW
  const most = Math.max(avail - 40 - 3 * ROW, least)
  const want = asked != null && Number.isFinite(asked) ? asked : avail * 0.4
  return Math.min(Math.max(want, least), most)
}

export function Pages({ room }: { room: number }) {
  const designKit = useDesignKit()
  const nameLease = useRenameLease(designKit.editor.host, designKit.doc)
  const { t, run, inspect, readOnly } = designKit
  const left = useLeft()
  const answer = useQuery<{ current: number; pages: PageRow[] }>('pages')
  const pages: PageRow[] = answer?.pages ?? inspect.pages.map((page) => ({ id: page.id, name: page.name, current: page.id === inspect.page, divider: false }))
  const current = answer?.current ?? inspect.page
  const filter = left.pageFilter.trim().toLowerCase()
  const filtering = filter !== ''
  const shown = pages.filter((page) => !filtering || (!page.divider && page.name.toLowerCase().includes(filter)))
  // The list is Tessera's ListBox; `scroller` is its element, for the overlay scroll bar.
  const wrap = useRef<HTMLDivElement>(null)
  const scroller = useRef<HTMLElement | null>(null)
  const list = useRef<ListHandle>(null)
  useLayoutEffect(() => {
    scroller.current = wrap.current?.querySelector<HTMLElement>('.kui-list') ?? null
  })
  const [menu, setMenu] = useState<{ x: number; y: number; page: PageRow } | null>(null)
  // A right-click opens the page's menu; it does not go to the page.
  const rightPress = useRef(false)

  // The current page's row scrolls into view when the page changes.
  useLayoutEffect(() => {
    if (shown.some((page) => page.id === current)) list.current?.scrollTo(String(current))
    // Only on a page change.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [current])

  const select = (page: PageRow) => {
    setLeft({ pagesFocus: true })
    if (page.divider || page.id === current) return
    // A page shown before goes back to its own view (the canvas restores it); a new one fits.
    const fits = rememberedPageView(designKit.doc, page.id) == null
    void run('page.select', { id: page.id }).then(() => (fits ? designKit.viewTo('view.zoomFit') : undefined))
  }

  const deletePage = async (id: number) => {
    if (devRefuses(designKit, 'page.delete')) return
    if ((await run('page.delete', { id })) != null) toast.info(t('Page deleted'))
  }

  const rename = (id: number) => {
    if (devRefuses(designKit, 'page.rename')) return
    void nameLease.open(id, () => setLeft({ renamePage: id }))
  }

  /** The index `page.move` takes for a page dropped at `target` (null: where it is already). */
  const moveIndex = (key: string, target: ListDropTarget): number | null => {
    const from = shown.findIndex((page) => String(page.id) === key)
    const at = shown.findIndex((page) => String(page.id) === target.key)
    if (from < 0 || at < 0) return null
    const gap = target.position === 'after' ? at + 1 : at
    if (gap === from || gap === from + 1) return null
    return gap > from ? gap - 1 : gap
  }

  const height = Math.min(pagesListHeight(left.pagesHeight, room), shown.length ? shown.length * PITCH - (PITCH - ROW) : 0)

  return (
    <>
      <div className="design-left-header" data-testid="design-pages-header">
        <Button variant="ghost" className="design-left-header-toggle" aria-expanded={left.pagesOpen} onClick={() => setLeft((now) => ({ pagesOpen: !now.pagesOpen }))} data-testid="design-pages-toggle">
          {t('Pages')}
        </Button>
        <IconButton size="2xs" icon={SearchIcon} label={t('Search pages')} className="design-left-header-button" style={{ right: readOnly ? 10 : 38 }} data-tip={t('Search pages')} pressed={left.pageSearch} data-testid="design-pages-search" onClick={() => setLeft((now) => ({ pageSearch: !now.pageSearch, pageFilter: '', pagesOpen: now.pageSearch ? now.pagesOpen : true }))} tooltip="none" />
        {!readOnly && <IconButton
          size="2xs"
          icon={PlusIcon}
          label={t('Add new page')}
          className="design-left-header-button"
          style={{ right: 10 }}
          data-tip={t('Add new page')}
          data-testid="design-pages-add"
          onClick={() => {
            setLeft({ pagesFocus: true })
            if (devRefuses(designKit, 'page.add')) return
            // The new page's name is open for typing (Enter keeps it), so a name typed right
            // away names it instead of pressing the + button again.
            void run<{ id?: number; divider?: boolean }>('page.add', {}).then((added) => {
              if (typeof added?.id === 'number' && !added.divider) rename(added.id)
            })
          }}
          tooltip="none"
        />}
      </div>
      {left.pagesOpen && left.pageSearch ? <SearchRow value={left.pageFilter} placeholder={t('Search pages')} onChange={(value) => setLeft({ pageFilter: value })} onClose={() => setLeft({ pageSearch: false, pageFilter: '' })} testId="design-pages-search-field" /> : null}
      {left.pagesOpen ? (
        <>
          <div
            ref={wrap}
            className="design-pages-wrap"
            onPointerDownCapture={(event) => {
              rightPress.current = event.button === 2
            }}
          >
            <ListBox
              handle={list}
              label={t('Pages')}
              className="design-pages-list design-scroll-hidden"
              style={{ height }}
              rows={shown.map((page) => ({
                key: String(page.id),
                label: page.divider ? '' : page.name,
                text: page.divider ? t('Divider') : page.name,
                className: 'design-page-row',
                labelClassName: `design-page-row-name ${page.id === current ? 'design-s11' : 'design-r11'}`,
                testId: `design-page-${page.id}`,
                data: {
                  current: page.id === current || undefined,
                  divider: (page.divider && left.renamePage !== page.id) || undefined,
                  // A layer dragged over the page: dropping moves it there.
                  'layer-drop': left.drag?.page === page.id || undefined,
                  'page-id': page.divider || page.id === current ? undefined : page.id,
                  'page-name': page.name,
                  'design-prefer': page.id === current && left.pagesFocus ? true : undefined,
                },
              }))}
              rowHeight={ROW}
              rowPitch={PITCH}
              selected={[String(current)]}
              // The arrows move; Enter or a click goes to the page. Space is the editor's (held, it
              // pans the canvas), as on the layers.
              selectionFollowsFocus={false}
              pageKeys={[' ']}
              onSelect={(_keys, { key }) => {
                const page = shown.find((one) => String(one.id) === key)
                if (rightPress.current) {
                  rightPress.current = false
                  return
                }
                if (page) select(page)
              }}
              onActivate={readOnly ? undefined : (key, event) => {
                if (event.type === 'dblclick') rename(Number(key))
              }}
              onRenameRequest={readOnly ? undefined : (key) => rename(Number(key))}
              onContextMenu={readOnly ? undefined : (key, event) => {
                const page = shown.find((one) => String(one.id) === key)
                const point = 'clientX' in event ? { x: event.clientX, y: event.clientY } : (() => {
                  const rect = (event.target as Element).getBoundingClientRect()
                  return { x: rect.left + 16, y: rect.bottom }
                })()
                rightPress.current = false
                if (page) setMenu({ ...point, page })
              }}
              renaming={left.renamePage != null ? String(left.renamePage) : null}
              onRename={(key, text) => {
                setLeft({ renamePage: null })
                const page = pages.find((one) => String(one.id) === key)
                nameLease.finish(page && text != null && text !== page.name && text.trim() !== '' ? run('page.rename', { id: page.id, name: text }) : undefined)
              }}
              renameTestId="design-page-rename"
              renameLabel={t('Rename')}
              draggable={!readOnly && !filtering}
              dropPositions="between"
              pointerDrag={readOnly ? undefined : {
                canDrop: (target, drag) => moveIndex(drag.from, target) != null,
                onDrop: (target, drag) => {
                  const to = moveIndex(drag.from, target)
                  if (to != null && !devRefuses(designKit, 'page.move')) void run('page.move', { id: Number(drag.from), index: to })
                },
                preview: (drag) => {
                  const page = shown.find((one) => String(one.id) === drag.from)
                  return <span className="design-drag-label design-r11">{page?.divider ? t('Divider') : page?.name}</span>
                },
              }}
              onKeyDown={readOnly ? undefined : (event) => {
                if ((event.key === 'Delete' || event.key === 'Backspace') && inspect.selection.length === 0 && left.pagesFocus && !left.renamePage && !(event.target instanceof HTMLInputElement)) {
                  event.preventDefault()
                  event.stopPropagation()
                  void deletePage(current)
                }
              }}
              testId="design-pages-list"
            />
          </div>
          <ScrollBar target={scroller} />
          <PagesSplitter shown={height} />
        </>
      ) : null}
      {menu ? (
        <ContextMenu
          anchor={{ left: menu.x, top: menu.y, right: menu.x, bottom: menu.y }}
          offset={0}
          portal
          returnFocus={menuReturn}
          onClose={() => setMenu(null)}
          testId="design-page-menu"
        >
          {menuRows([
            { label: t('Rename page'), onSelect: () => rename(menu.page.id), testId: 'design-page-menu-rename' },
            { label: t('Duplicate page'), onSelect: () => !devRefuses(designKit, 'page.duplicate') && void run('page.duplicate', { id: menu.page.id }), testId: 'design-page-menu-duplicate' },
            { label: t('Delete page'), onSelect: () => void deletePage(menu.page.id), testId: 'design-page-menu-delete' },
          ])}
        </ContextMenu>
      ) : null}
    </>
  )
}

/** The line between the pages and the layers: drag to size the list, double-click for the default. */
function PagesSplitter({ shown }: { shown: number }) {
  const [active, setActive] = useState(false)
  return (
    <div
      className="design-pages-splitter"
      data-active={active || undefined}
      data-testid="design-pages-splitter"
      onDoubleClick={() => setLeft({ pagesHeight: null })}
      onPointerDown={(event) => {
        if (event.button !== 0) return
        event.preventDefault()
        const target = event.currentTarget
        target.setPointerCapture(event.pointerId)
        setActive(true)
        const start = event.clientY
        const move = (e: PointerEvent) => setLeft({ pagesHeight: shown + e.clientY - start })
        const up = () => {
          target.removeEventListener('pointermove', move)
          target.removeEventListener('pointerup', up)
          setActive(false)
        }
        target.addEventListener('pointermove', move)
        target.addEventListener('pointerup', up)
      }}
    />
  )
}
