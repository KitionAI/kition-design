/**
 * The DesignKit editor: kit-editor's session, commands and frame (Menus display: the engine's menus in
 * the frame's top bar, with Undo, Redo and Save; the status bar with the zoom), and inside it the
 * upstream editor's layout (`Shell`). The frame draws KitCommon 1.0's shared parts from the kit's
 * data: the export dialog (`exportOptions`), the comments panel (`commentOptions`; the kit draws
 * the pins), the find bar and Properties. See web/README.md.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { Select, toast } from '@kition/tessera/ui'
import {
  EditorFrame,
  HAND_TOOL,
  type KitOwnKey,
  KitEditorProvider,
  useEngineTools,
  useFrameFind,
  useKitEditorState,
  useKitSession,
  type ExportField,
  type ExportOptions,
  type FindNamedObject,
  type HostConnection,
  type KitCanvasHandle,
  type KitCanvasView,
  type KitViewState,
} from '@kition/sdk/editor'
import manifest from '../../kit.json'
import { useCommentOptions, type ListedThread } from './comments/options'
import { DesignAssets } from './kit/assets'
import { hostAssetStore } from './kit/hostAssets'
import { useDesignViewState } from './kit/viewState'
import { agentLeaseScope, useDesignLeases } from './kit/leases'
import { engineManifest } from './engine'
import { DESIGN_OVERLAY_STYLE, drawDesignOverlay } from './canvas/engineOverlays'
import { DesignKitProvider, useDesignKit, useView, type ShellUi } from './kit/context'
import { dispatchFromAnswer, dispatchUiRequests } from './kit/requests'
import { EMPTY_INSPECT, describe, type DesignInspect, type LeftTab, type RightTab } from './kit/types'
import { Shell } from './shell/Shell'
import { shellKeyDown } from './shell/keys'
import { LibraryFiles } from './left/libraryFiles'
import { interceptCommand } from './menus/invoke'
import { clipboardCommand, setPlainRun } from './menus/clipboard'
import { DEFAULT_MENU, VIEWER_COMMANDS } from './menus/catalog'
import { BOARD_ONLY, NOT_OFFERED, keymapKeyDown, shortcutRows, useKeymap } from './menus/keymap'
import { useMenuTabs } from './menus/model'
import type { DesignStrings } from './strings'
import { runInText } from './kit/textEditing'
import { onDevicePixels, placedHandleRef } from './canvas/view'
import { documentBase, runExport } from './design/exportFiles'

/** The hand is the host's (kit-editor's pan); every other tool runs in the engine. */
const HOST_TOOLS = { hand: HAND_TOOL }

/** The formats that draw layers. A movie plays a prototype and .fig writes the whole file. */
const PICTURES = ['png', 'jpg', 'webp', 'svg', 'pdf', 'xml'] as const

/** The pencil's stroke keeps every sample: none gives way to the next while the engine answers. */
const keepsDragSamples = (tool: string) => tool === 'pencil'

/** How long the changes rest before the design's images are synced with the host's store, ms. */
const ASSET_SYNC_PAUSE_MS = 150

const message = (error: unknown) => (error instanceof Error ? error.message : String(error))

export function App({ host, strings }: { host: HostConnection; strings: DesignStrings }) {
  const readOnly = host.readOnly === true
  const viewer = readOnly && !host.init.document.comments?.canComment
  const module = useMemo(() => engineManifest(viewer), [viewer])
  // The person's view kept with the host after each save (kit/viewState.ts; the keeper is made below).
  const keptViewState = useRef<() => KitViewState | undefined>(() => undefined)
  const sessionOptions = useMemo(() => ({ agentLeaseScope, viewState: () => keptViewState.current() }), [])
  const { session, scrub } = useDesignLeases(host, useKitSession(host, module, describe, sessionOptions), strings.t)
  // Failures show as the upstream editor's toast: the engine's own message.
  const report = useCallback((_title: string, error: unknown) => toast.error(message(error)), [])
  const base = useKitEditorState(session, host, strings.t, 'design', strings.phrase, undefined, { report })
  // The design's images in the host's asset store (kit/assets.ts): kept there once, and the engine
  // handed the bytes of those it names and lacks, at open and after every change.
  const designAssets = useMemo(() => {
    const doc = session.doc
    return doc
      ? new DesignAssets(hostAssetStore(host), {
          assets: async () => JSON.parse(await doc.invoke<string>('assets')) as Array<{ asset: string; mime: string }>,
          bytes: (ref) => doc.invoke<Uint8Array>('assetBytes', ref),
          wanted: async () => JSON.parse(await doc.invoke<string>('wantedAssets')) as string[],
          give: (ref, bytes) => doc.invoke<boolean>('addAsset', ref, bytes),
        })
      : null
  }, [host, session.doc])
  const settleTool = session.tool
  useEffect(() => {
    if (!designAssets) return
    // Once the changes rest (not on every sample of a drag, which places no image): bytes handed
    // over change what the canvas shows, so the editor takes the engine's new state.
    const timer = window.setTimeout(() => void designAssets.sync().then((took) => took && settleTool('tool', [], true)), ASSET_SYNC_PAUSE_MS)
    return () => window.clearTimeout(timer)
  }, [session.change.revision, designAssets, settleTool])
  // Commands only ask for UI (dialogs, panels): their answers' requests go to whoever shows it.
  // Whether a text is being edited on the canvas (the Edit commands then act on its characters).
  const editingText = useRef(false)
  // The frame's comments panel lists every page's threads, as the person sees them (their read
  // state); `comment.list` alone answers the current page's. It reads them through the binding's
  // panel query (`comments`), which runs no command (a run moves the session's revision, and the
  // frame schedules the next read). The SDK coalesces these reads and defers them during drags.
  const latestBase = useRef(base)
  latestBase.current = base
  const [listed, setListed] = useState<ListedThread[]>([])
  // The engine whose threads `listed` holds (none listed yet: the kept read state waits).
  const listedFor = useRef<unknown>(null)
  const query = useMemo(
    () =>
      async <R,>(name: string, params?: Record<string, unknown>): Promise<R | null> => {
        const now = latestBase.current
        if (name !== 'comment.list') return now.query<R>(name, params)
        const doc = now.session.doc
        if (!doc) return null
        const me = now.host.init.document.comments?.me
        const key = JSON.stringify({ page: 'all', sort: 'page', ...(me ? { author: me } : {}), ...params })
        try {
          const answer = JSON.parse(await doc.invoke<string>('query', 'comments', key)) as { threads: ListedThread[] }
          if (latestBase.current.session.doc === doc) {
            listedFor.current = doc
            setListed(answer.threads)
          }
          return answer as R
        } catch {
          if (latestBase.current.session.doc === doc) setListed([])
          return null
        }
      },
    [],
  )
  const editor = useMemo(() => {
    const plain = async (id: string, params?: Record<string, unknown>) => {
      // Commands the editor shows a dialog for, or runs itself (the menus package).
      if (readOnly && !VIEWER_COMMANDS.has(id) && !base.comments?.has(id)) return null
      if (interceptCommand(id, params)) return null
      if (editingText.current) {
        const inText = await runInText(id, params, base.run)
        if (inText !== undefined) return inText
      }
      const answer = await base.run(id, params)
      dispatchFromAnswer(answer)
      return answer
    }
    // Copy, Cut and Paste go through the system clipboard (menus/clipboard.ts), which runs its
    // commands through `plain`.
    setPlainRun(plain)
    const commands = readOnly ? base.commands.filter(cmd => VIEWER_COMMANDS.has(cmd.id) || base.comments?.has(cmd.id)) : base.commands
    const byId = readOnly ? new Map(commands.map(cmd => [cmd.id, cmd])) : base.byId
    return { ...base, commands, byId, query, run: (id: string, params?: Record<string, unknown>) => clipboardCommand(id, params) ?? plain(id, params) }
  }, [base, query, readOnly])
  const engineTools = useEngineTools(session.tool, session.doc != null && !readOnly, session.change, {
    initial: 'move',
    hostTools: HOST_TOOLS,
    onDialog: (name, params) => dispatchUiRequests([{ kind: name, data: params }]),
  // What the engine has to say (a part of the file it could not read, a click that failed).
  useEffect(() => {
    if (engineTools.status) toast.info(engineTools.status)
  }, [engineTools.status])
    // The engine's overlays in the upstream editor's style (canvas/engineOverlays.ts).
    overlayStyle: DESIGN_OVERLAY_STYLE,
    drawOverlay: drawDesignOverlay,
    keepsDragSamples,
  })
  // The shared read-only canvas runs the hand. Select-to-inspect uses only a hit test and
  // selection commands. Neither viewer tool selects an engine editing tool.
  const [viewerTool, setViewerTool] = useState('move')
  const tools = readOnly ? {
    ...engineTools, active: viewerTool, canvasTool: HAND_TOOL, decorate: null, wantsText: false,
    select: (id: string) => { if (id === 'move' || id === 'hand') setViewerTool(id) },
    keyDown: () => false,
  } : engineTools
  editingText.current = session.state?.editing === 'text' || tools.wantsText
  // The canvas handle, its view the one on the screen (see placedHandleRef).
  const canvas = useMemo(placedHandleRef, [])
  const [view, setView] = useState<KitCanvasView | null>(null)
  const [rightTab, setRightTab] = useState<RightTab>('design')
  const [leftTab, setLeftTab] = useState<LeftTab>('file')
  const [leftOpen, setLeftOpen] = useState(true)
  const [mainMenu, setMainMenu] = useState(false)
  const [actions, setActions] = useState(false)
  // View > Panels > Show/Hide UI: the panels, the toolbar and the help button go, the canvas stays.
  const [uiHidden, setUiHidden] = useState(false)
  const toggleUi = useCallback(() => setUiHidden((hidden) => !hidden), [])
  const ui = useMemo<ShellUi>(
    () => ({ rightTab, setRightTab, leftTab, setLeftTab, leftOpen, setLeftOpen, uiHidden, toggleUi, mainMenu, setMainMenu, actions, setActions }),
    [actions, leftOpen, leftTab, mainMenu, rightTab, toggleUi, uiHidden],
  )
  const inspect = session.state ?? EMPTY_INSPECT
  // The person's view (G7) and the threads they read (G6): kept by the host, never in the file.
  const latestView = useRef<{ view: KitCanvasView | null; area: DesignInspect['area'] }>({ view: null, area: inspect.area })
  latestView.current.area = inspect.area
  const latestListed = useRef(listed)
  latestListed.current = listed
  const pageIds = useMemo(() => (session.state ? session.state.pages.map((p) => String(p.id)) : null), [session.state?.pages])
  const sessionRun = session.run
  const viewKeeper = useDesignViewState({
    host,
    doc: session.doc,
    pages: pageIds,
    page: session.state ? String(session.state.page) : null,
    activate: (page) => sessionRun('page.select', { id: Number(page) }),
    camera: () => {
      const { view: shown, area } = latestView.current
      return shown ? { x: shown.x + area.x, y: shown.y + area.y, zoom: shown.zoom } : null
    },
    threads: () => (listedFor.current === session.doc ? latestListed.current : null),
    markUnread: async (ids) => {
      const me = host.init.document.comments?.me
      for (const id of ids) await sessionRun('comment.markRead', { id, read: false, ...(me ? { author: me } : {}) })
    },
  })
  keptViewState.current = viewKeeper.current
  const keptView = useMemo(() => ({ ready: viewKeeper.ready, camera: viewKeeper.camera }), [viewKeeper.ready, viewKeeper.camera])
  const { moved: viewMoved } = viewKeeper
  useEffect(() => viewMoved(), [listed, viewMoved])
  const engine = session.doc
  const shownView = useRef<{ engine: unknown; view: KitCanvasView } | null>(null)
  const snapping = useRef(false)
  const onView = useCallback(
    (next: KitCanvasView) => {
      // On whole device pixels: the canvas reports a new view before the screen shows it, so
      // the view moved here is the one painted. Once: a pan bound may put it back off them.
      const snapped = snapping.current ? null : onDevicePixels(next, window.devicePixelRatio || 1)
      if (snapped && canvas.current) {
        snapping.current = true
        try {
          canvas.current.panTo(snapped.x, snapped.y)
        } finally {
          snapping.current = false
        }
        return
      }
      // The canvas reports its view after every frame it draws: only a moved one (or a new
      // document's) is news.
      const was = shownView.current
      if (was && was.engine === engine && was.view.x === next.x && was.view.y === next.y && was.view.zoom === next.zoom && was.view.width === next.width && was.view.height === next.height) return
      shownView.current = { engine, view: next }
      setView(next)
      latestView.current.view = next
      viewMoved()
      // The engine's view (for View commands, chrome and hit tests); never an edit.
      void engine?.invoke('setViewport', next.x, next.y, next.width, next.height, next.zoom).catch(() => undefined)
    },
    [canvas, engine, viewMoved],
  )
  // The same elements after every engine answer (this component renders again for each, with
  // kit-editor's new session): the editor's own components render again only for what they read
  // (DesignKitProvider's context, `useTools`, `useView`), not for every hover and drag sample.
  const content = useMemo(
    () => (
      <>
        <Frame canvas={canvas} onView={onView} listed={listed} />
        <LibraryFiles />
      </>
    ),
    [canvas, onView, listed],
  )

  return (
    <KitEditorProvider editor={editor} tools={tools}>
      <DesignKitProvider scrub={scrub} editor={editor} inspect={inspect} strings={strings} canvas={canvas} view={view} tools={tools} ui={ui} keptView={keptView}>
        {content}
      </DesignKitProvider>
    </KitEditorProvider>
  )
}

/** Commands whose keys the frame does not bind (keymap.ts `NOT_OFFERED`: the keyboard marquee). */
const notOffered = (id: string) => NOT_OFFERED.has(id)
/** In a design file also the whiteboard's tools (keymap.ts `BOARD_ONLY`): neither listed nor bound. */
const notOfferedInDesign = (id: string) => NOT_OFFERED.has(id) || BOARD_ONLY.has(id)

function Frame({ canvas, onView, listed }: { listed: ListedThread[]; canvas: React.RefObject<KitCanvasHandle | null>; onView: (view: KitCanvasView) => void }) {
  const designKit = useDesignKit()
  // The top bar's menus are the main menu's (the menus package), so both agree.
  const tabs = useMenuTabs()
  // The frame's own keys, before its command shortcuts: the shell's, then every binding's second keys.
  const keymap = useKeymap()
  const [layerNames, setLayerNames] = useState('find')
  const { run, t } = designKit
  const { byId } = designKit.editor
  const { menuLabel } = designKit.strings
  // The frame's list of shortcuts (CM-S8) lists the engine commands' first keys; the keymap adds the rest.
  const shortcuts = useMemo(() => shortcutRows(keymap, (id) => byId.get(id)?.shortcut, menuLabel, t), [byId, keymap, menuLabel, t])
  const exportOptions = useExportOptions()
  const commentOptions = useCommentOptions(listed)
  // The status bar's zoom control shows the canvas's zoom.
  const zoom = useView()?.zoom ?? null
  return (
    <EditorFrame
      // An edit saves itself a moment later (KitCommon CM-S11): the top bar says Saved, and Save
      // shows only while an edit waits. A read-only document has nothing to save.
      autosave={!designKit.readOnly}
      ownKeys={manifest.ui.keys as KitOwnKey[]}
      tabs={tabs}
      defaultTab={DEFAULT_MENU}
      canvas={canvas}
      zoom={zoom}
      hiddenCommands={designKit.inspect.kind === 'board' ? notOffered : notOfferedInDesign}
      exportOptions={exportOptions}
      commentOptions={commentOptions}
      shortcuts={shortcuts}
      findOptions={{
        options: (
          <Select size="2xs" aria-label={t('Layer names')} value={layerNames} onChange={(event) => setLayerNames(event.target.value)}>
            <option value="find">{t('Find layer names')}</option>
            {!designKit.readOnly && <option value="both">{t('Find and replace layer names')}</option>}
            <option value="neither">{t('Text only')}</option>
          </Select>
        ),
        params: () => layerNames === 'find' ? {} : { layerNames: layerNames === 'both' },
        onFindAll: (text, params) => void run('edit.find', { ...params, text, all: true }),
        onMatch: (match) => { if (match === null) void run('edit.find', { text: '' }) },
        // The page's frames by name, in reading order (Home and End's): Names in the find bar.
        names: {
          list: async () => (await designKit.query<{ frames: FindNamedObject[] }>('prototype')).frames.map(({ id, name }) => ({ id: String(id), name })),
          reveal: (frame) => void run('select.set', { ids: [Number(frame.id)] }).then(() => designKit.viewTo('view.zoomSelection')),
          rename: (frame, name) => run('object.rename', { ids: [Number(frame.id)], name }),
          label: t('Frame names'),
        },
      }}
      zoomControl={{ onActualSize: () => void designKit.viewTo('view.zoom100') }}
      onKeyDown={(event) => shellKeyDown(designKit, event) || keymapKeyDown(designKit, keymap, event)}
    >
      <Shell onView={onView} />
      <FindRowEscape />
    </EditorFrame>
  )
}

/**
 * Escape closes the find bar from its second row too (Find in, Layer names): the bar's own fields
 * take Escape themselves, its choices do not, and the key would stay in the bar.
 * It also closes the bar when no control holds the keyboard (the frame itself or the page's body
 * has it): a click on Replace in Safari does not focus the button, and Replace greying itself out
 * after renaming the last match drops the focus; the canvas would take that Escape first, and the
 * bar stayed open over the canvas.
 */
function FindRowEscape() {
  const find = useFrameFind()
  const latest = useRef(find)
  latest.current = find
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const target = event.target
      if (event.key !== 'Escape' || event.defaultPrevented || !latest.current?.open || !(target instanceof Element)) return
      const nowhere = target === document.body || target === document.documentElement || target.classList.contains('kui-app')
      if (!nowhere && (!target.closest('.kui-find-row') || target.closest('input, textarea'))) return
      event.preventDefault()
      event.stopPropagation()
      latest.current.close()
    }
    document.addEventListener('keydown', onKeyDown, true)
    return () => document.removeEventListener('keydown', onKeyDown, true)
  }, [])
  return null
}

const EXPORT_LABELS: Record<string, string> = {
  duration: 'export.duration', fps: 'export.fps', sourceAudio: 'export.sourceAudio',
  contentsOnly: 'Contents only', includeBoundingBox: 'Include bounding box',
  svgOutlineText: 'Outline text', svgSimplifyStroke: 'Simplify stroke', svgIdAttribute: 'Include id attribute',
  vdCompat: 'Compatibility', cropMarks: 'Crop marks', bleedMarks: 'Bleed marks', cmyk: 'CMYK colour',
}

/**
 * The export dialog's data (KitCommon CM-F8): the selection, this page or frames by number for
 * the formats that draw layers (`.fig` is always the whole file), and the fields `file.export`'s
 * schema does not draw by itself. The engine writes the files (`runExport`).
 */
function useExportOptions(): ExportOptions {
  const designKit = useDesignKit()
  const { t } = designKit
  const latest = useRef(designKit)
  latest.current = designKit
  const { doc, query } = designKit
  const [sizePresets, setSizePresets] = useState<ExportOptions['sizePresets']>([])
  useEffect(() => {
    if (!doc) return
    let active = true
    // The Frame tool and export use the same catalogue, fixed for the lifetime of the engine.
    void query<Array<{ name: string; width: number; height: number }>>('framePresets').then((rows) => {
      if (active) setSizePresets(rows.map(({ name, width, height }) => ({ id: name, label: name, width, height })))
    }).catch(() => { if (active) setSizePresets([]) })
    return () => { active = false }
  }, [doc, query])
  const selected = designKit.inspect.selection.length > 0
  const single = designKit.inspect.selection.length === 1
  return useMemo<ExportOptions>(
    () => ({
      scopes: [
        { id: 'selection', label: t('Selection'), formats: PICTURES, disabled: !selected, params: () => ({ ids: latest.current.inspect.selection.map(String) }) },
        { id: 'page', label: t('This page'), formats: PICTURES, params: () => ({ ids: [String(latest.current.inspect.page)] }) },
        { id: 'frames', label: t('Frames'), formats: PICTURES, range: true },
        { id: 'prototype', label: t('export.prototype'), formats: ['mp4'] },
        { id: 'selectedFrame', label: t('export.selectedFrame'), formats: ['mp4'], disabled: !single, params: () => ({ ids: latest.current.inspect.selection.map(String) }) },
      ],
      defaultScope: () => latest.current.inspect.selection.length ? 'selection' : 'page',
      sizePresets,
      fields: (value, _scope, made) => {
        const pixels = value.sizing === 'pixels'
        const fields = made.filter((field) =>
          !['assets', 'exportSettings', 'zip', 'suffix', 'page'].includes(field.name)
          && (field.name !== 'size' || (pixels && field.kind === 'size'))
          && (field.name !== 'scale' || !pixels),
        )
        // The mode chooses which sizing parameters to submit. The SDK assembles the
        // command from the visible fields and leaves this UI choice in the dialog.
        const sizing: ExportField = {
          kind: 'choice', name: 'sizing', label: t('Size by'), formats: ['png', 'jpg', 'webp'], default: 'scale',
          options: [{ value: 'scale', label: t('Scale') }, { value: 'pixels', label: t('Fit within frame size') }],
        }
        const bleed: ExportField = { kind: 'number', name: 'bleed', label: t('Bleed'), formats: ['pdf'], min: 0, max: 144, unit: 'pt' }
        return [sizing, ...fields.map((field) => {
          if (field.kind === 'size') return { ...field, default: sizePresets?.[0] }
          const label = EXPORT_LABELS[field.name]
          return label ? { ...field, label: t(label) } : field
        }), bleed]
      },
      formatLabels: { webp: 'WebP', xml: t('export.xml'), fig: t('export.fig'), mp4: t('export.mp4') },
      run: (params, { editor }) => runExport(editor, params, documentBase(editor)),
    }),
    [selected, single, sizePresets, t],
  )
}
