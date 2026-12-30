import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react'
import { EditorFrame, KitEditorProvider, catalogTabs, createKitStrings, fileTab, pasteFromMenu, useKitEditorState, useKitSession, type HostConnection, type KitCanvasHandle, type KitCommand, type Phrases } from '@kition/base/editor'
import { Bindings } from './Bindings'
import { Stage, areaOfChosen } from './canvas/Stage'
import { PageViews } from './design/pages'
import { describe, engineManifest } from './engine'
import { exportOptions } from './exports'
import { canvasKey } from './keys'
import { LOOKING, SHORTCUTS, isForPanels, menuRows, type OwnCommand } from './menus'
import { LayerMenu } from './panels/LayerMenu'
import { Drafts } from './make/drafts'
import { createMaking } from './make/session'
import { Bar } from './panels/Bar'
import { Pages } from './panels/Pages'
import { Properties } from './panels/Properties'
import { Side, SideTabs } from './panels/Side'
import { SizesDialog } from './panels/SizesDialog'
import { Start } from './panels/Start'
import { useAssets } from './pictures/assets'
import { Pictures } from './pictures/pictures'
import { CATALOGS } from './strings'
import { alignChosen, copyChosen, distributeChosen, pasteText, selectAll, type Alignment } from './view/actions'
import { startLive, type Answer } from './view/live'
import { createStore, useStore } from './view/store'
import { FIRST_VIEW, choose, follow, type Tool, type View } from './view/view'
import { DesignProvider, together, type OpenDesign } from './openDesign'

/** A value once it has stayed the same for a while: what a drag gives in between is left out. */
function useSettled<T>(value: T, wait: number): T {
  const [settled, setSettled] = useState(value)
  useEffect(() => {
    const timer = window.setTimeout(() => setSettled(value), wait)
    return () => window.clearTimeout(timer)
  }, [value, wait])
  return settled
}

/** A design: its pages on the canvas, what can be put on them at the left, and the frame every kit has. */
export function App({ host, phrase }: { host: HostConnection; phrase: Phrases }) {
  const t = useMemo(() => createKitStrings(CATALOGS, host.init.locale), [host])
  const engine = useMemo(engineManifest, [])
  const session = useKitSession(host, engine, describe)
  const editor = useKitEditorState(session, host, t, 'design', phrase)
  const canvas = useRef<KitCanvasHandle>(null)
  const [zoom, setZoom] = useState(1)
  const [started, setStarted] = useState(false)
  const view = useMemo(() => createStore<View>(FIRST_VIEW), [])
  const { byId } = editor
  const { doc, state: design } = session
  const change = session.change.revision
  const readOnly = host.readOnly === true
  const morePages = byId.get('page.insert')?.enabled !== false

  const views = useMemo(() => (doc ? new PageViews(doc) : null), [doc])
  const pictures = useMemo(() => (doc ? new Pictures(doc) : null), [doc])
  const drafts = useMemo(() => new Drafts((ref) => (doc ? doc.invoke<Uint8Array>('assetBytes', ref).catch(() => null) : Promise.resolve(null))), [doc])
  useEffect(() => () => drafts.dispose(), [drafts])
  const making = useMemo(createMaking, [doc])
  const language = host.init.locale.toLowerCase().startsWith('zh') ? 'zh' : 'en'
  useEffect(() => () => pictures?.dispose(), [pictures])
  const assets = useAssets(host, doc, String(useSettled(change, 400)), () => {
    pictures?.again()
    views?.again()
  })

  const page = useStore(view, (now) => now.page)
  const showsLayers = useStore(view, (now) => now.side === 'layers')
  const more = useStore(view, (now) => now.more)
  const count = useStore(view, (now) => now.selected.length)
  useEffect(() => {
    if (design) follow(view, design)
  }, [design, view])
  useEffect(() => {
    if (!views || !design) return
    // The page that is worked on first, then the others.
    const ids = design.pages.map(({ id }) => id)
    views.want(page && ids.includes(page) ? [page, ...ids.filter((id) => id !== page)] : ids, change)
  }, [change, design, page, views])

  const latestEditor = useRef(editor)
  latestEditor.current = editor
  const calls = useMemo(() => {
    const parsed = (answer: string | null): Answer | null => (answer === null ? null : (JSON.parse(answer) as Answer))
    const run: OpenDesign['run'] = async (command, params) => parsed(await latestEditor.current.run(command, params))
    return {
      run,
      steps: async (steps, at) => {
        const [only] = steps
        if (!only) return []
        const { command, params } = together(steps)
        const answer = at === undefined ? await run(command, params) : parsed(await latestEditor.current.run(command, params, { revision: at }))
        return answer && (steps.length === 1 ? [answer] : (answer.results as Answer[]))
      },
      query: (command, params) => latestEditor.current.query(command, params),
      live: () =>
        startLive(
          async (command, params, step) => parsed(await latestEditor.current.run(command, params, { replaces: step })),
          (step) => latestEditor.current.session.takeBack(step),
        ),
    } satisfies Partial<OpenDesign>
  }, [])

  const openDesign = useMemo<OpenDesign | null>(() => (design && doc && views && pictures ? { design, doc, change, views, pictures, assets, host, drafts, making, view, ...calls, readOnly, morePages, t, language, phrase } : null), [assets, calls, change, design, doc, drafts, host, language, making, morePages, phrase, pictures, readOnly, t, view, views])
  const latest = useRef(openDesign)
  latest.current = openDesign

  const showChosen = useCallback(() => {
    const area = latest.current && areaOfChosen(latest.current)
    if (area) canvas.current?.show(area)
  }, [])
  const paste = useCallback(() => {
    void pasteFromMenu(host).then((taken) => {
      // The system's clipboard is closed to the page: what was copied here is still known.
      if (!taken && latest.current) void pasteText(latest.current, null)
    })
  }, [host])

  const own = useCallback(
    (command: OwnCommand) => {
      const now = latest.current
      if (!now) return
      if (command === 'edit.copy') {
        const text = copyChosen(now)
        if (text) void navigator.clipboard?.writeText(text).catch(() => undefined)
      } else if (command === 'edit.paste') paste()
      else if (command === 'edit.selectAll') selectAll(now)
      else if (command === 'view.layers') view.set({ side: view.get().side === 'layers' ? null : 'layers' })
      else if (command === 'view.more') view.set({ more: !view.get().more })
      else if (command === 'view.zoomToSelection') showChosen()
      else if (command === 'arrange.distributeAcross') void distributeChosen(now, 'horizontal')
      else if (command === 'arrange.distributeDown') void distributeChosen(now, 'vertical')
      else if (command.startsWith('tool.')) view.set({ tool: command.slice('tool.'.length) as Tool, editing: null })
      else if (command.startsWith('arrange.')) void alignChosen(now, command.slice('arrange.'.length) as Alignment)
      else void latestEditor.current.run(command)
    },
    [paste, showChosen, view],
  )

  const tabs = useMemo(
    () => [
      fileTab({ byId: byId as Map<string, KitCommand>, host, t: editor.t }),
      ...catalogTabs(menuRows(t), {
        phrase,
        view: ['Edit', 'View'],
        ...(readOnly ? { hidden: (row) => row.path[0] === 'Edit' && !LOOKING.has(row.command) } : {}),
        checked: (command) => (command === 'kit:view.layers' ? showsLayers : command === 'kit:view.more' ? more : undefined),
        onKitCommand: (command) => own(command.slice('kit:'.length) as OwnCommand),
      }),
    ],
    [byId, editor.t, host, more, own, phrase, readOnly, showsLayers, t],
  )

  const exporting = useMemo(() => exportOptions(t, view, () => latest.current?.design ?? null, count > 0), [count, design, page, t, view])
  // The text a search found is chosen, and comes into view when it is outside.
  const finding = useMemo(
    () => ({
      onMatch: (match: Record<string, unknown> | null) => {
        const [now, id] = [latest.current, match?.id]
        if (!now || typeof id !== 'string' || !now.design.layers.has(id)) return
        choose(view, now.design, [id])
        const [area, seen] = [areaOfChosen(now), canvas.current?.view()]
        if (!area || !seen) return
        const outside = area.x1 < seen.x || area.y1 < seen.y || area.x0 > seen.x + seen.width / seen.zoom || area.y0 > seen.y + seen.height / seen.zoom
        if (outside) showChosen()
      },
      selectionText: () => {
        const now = latest.current
        const { editing, range } = view.get()
        const words = (editing && now?.design.layers.get(editing)?.text) || ''
        return [...words].slice(...range).join('') || null
      },
    }),
    [showChosen, view],
  )
  const shortcuts = useMemo(() => SHORTCUTS.map(({ group, label, keys }) => ({ group: t(group), label: t(label), keys })), [t])
  const menu = useCallback(() => <LayerMenu onPaste={paste} />, [paste])

  const empty = design !== null && design.layers.size === 0 && design.pages.length < 2
  const starting = empty && !started && !readOnly
  const working = openDesign !== null && !starting
  const pages = design?.pages.length ?? 0
  return (
    <KitEditorProvider editor={editor}>
      <DesignProvider value={openDesign}>
        <EditorFrame
          tabs={tabs}
          autosave
          options={working ? <Bar /> : null}
          rail={working ? <SideTabs /> : null}
          sidebar={working ? <Side menu={menu} /> : null}
          panels={working && more ? <Properties assets={assets} /> : null}
          exportOptions={exporting}
          findOptions={finding}
          canvas={canvas}
          zoom={zoom}
          hiddenCommands={isForPanels}
          shortcuts={shortcuts}
          onKeyDown={(event: KeyboardEvent<HTMLDivElement>) => latest.current !== null && !view.get().sizes && !starting && canvasKey(latest.current, event, showChosen)}
          keyboardHome={() => document.querySelector<HTMLElement>('.design-stage')}
          status={
            design ? (
              <span className="design-facts" data-testid="design-facts">
                <span>{t(pages === 1 ? 'pages.one' : 'pages.other', { count: pages })}</span>
                {count ? <span>{t(count === 1 ? 'chosen.one' : 'chosen.other', { count })}</span> : null}
              </span>
            ) : null
          }
        >
          <div className="design-body">
            {openDesign ? (
              <>
                <Bindings assets={assets} />
                <div className="design-middle">
                  <Stage canvas={canvas} assets={assets} onZoom={setZoom} menu={menu} />
                  {starting ? <Start onDone={() => setStarted(true)} /> : null}
                </div>
                {starting ? null : <Pages />}
                <SizesDialog />
              </>
            ) : null}
          </div>
        </EditorFrame>
      </DesignProvider>
    </KitEditorProvider>
  )
}
