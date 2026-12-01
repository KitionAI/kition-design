/**
 * The DesignKit editor: kit-editor's session, commands and frame (Menus display: the engine's menus in
 * the frame's top bar, with Undo, Redo and Save; the status bar with the zoom), and inside it the
 * upstream editor's layout (`Shell`). The frame draws KitCommon 1.0's shared parts from the kit's
 * data: the export dialog (`exportOptions`), the comments panel (`commentOptions`; the kit draws
 * the pins), the find bar and Properties. See web/README.md.
 */
import { useCallback, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { toast } from '@kition/tessera/ui'
import {
  EditorFrame,
  HAND_TOOL,
  isMac,
  KitEditorProvider,
  useEngineTools,
  useKitEditorState,
  useKitSession,
  type CommentAnchor,
  type CommentsOptions,
  type ExportOptions,
  type HostConnection,
  type KitCanvasHandle,
  type KitCanvasView,
} from '@kition/sdk/editor'
import { engineManifest } from './engine'
import { DESIGN_OVERLAY_STYLE, drawDesignOverlay } from './canvas/engineOverlays'
import { DesignKitProvider, useDesignKit, useView, type ShellUi } from './kit/context'
import { dispatchFromAnswer, dispatchUiRequests } from './kit/requests'
import { EMPTY_INSPECT, describe, type LeftTab, type RightTab } from './kit/types'
import { Shell } from './shell/Shell'
import { shellKeyDown } from './shell/keys'
import { LibraryFiles } from './left/libraryFiles'
import { interceptCommand } from './menus/invoke'
import { clipboardCommand, setPlainRun } from './menus/clipboard'
import { DEFAULT_MENU } from './menus/catalog'
import { NOT_OFFERED, keymapKeyDown, useKeymap } from './menus/keymap'
import { useMenuTabs } from './menus/model'
import type { DesignStrings } from './strings'
import { runInText } from './kit/textEditing'
import { onDevicePixels, placedHandleRef } from './canvas/view'
import { documentBase, runExport } from './design/exportFiles'

/** The hand is the host's (kit-editor's pan); every other tool runs in the engine. */
const HOST_TOOLS = { hand: HAND_TOOL }

/** The formats that draw layers (every format but `.fig`, which is always the whole file). */
const PICTURES = ['png', 'jpg', 'webp', 'svg', 'pdf', 'xml'] as const

/** The pencil's stroke keeps every sample: none gives way to the next while the engine answers. */
const keepsDragSamples = (tool: string) => tool === 'pencil'

const message = (error: unknown) => (error instanceof Error ? error.message : String(error))

export function App({ host, strings }: { host: HostConnection; strings: DesignStrings }) {
  const manifest = useMemo(engineManifest, [])
  const session = useKitSession(host, manifest, describe)
  // Failures show as the upstream editor's toast: the engine's own message.
  const report = useCallback((_title: string, error: unknown) => toast.error(message(error)), [])
  const base = useKitEditorState(session, host, strings.t, 'design', strings.phrase, undefined, { report })
  // Commands only ask for UI (dialogs, panels): their answers' requests go to whoever shows it.
  // Whether a text is being edited on the canvas (the Edit commands then act on its characters).
  const editingText = useRef(false)
  // The frame's comments panel lists every page's threads, as the person sees them (their read
  // state); `comment.list` alone answers the current page's. It reads them through the binding's
  // panel query (`comments`), which runs no command (a run moves the session's revision, and the
  // frame reads the threads again on every revision). The function stays the same object, and
  // while a pointer gesture runs the threads are the ones from before it, as the panels' are.
  const latestBase = useRef(base)
  latestBase.current = base
  const threads = useRef<{ key: string; answer: unknown } | null>(null)
  const query = useMemo(
    () =>
      async <R,>(name: string, params?: Record<string, unknown>): Promise<R | null> => {
        const now = latestBase.current
        if (name !== 'comment.list') return now.query<R>(name, params)
        const doc = now.session.doc
        if (!doc) return null
        const me = now.host.init.document.comments?.me
        const key = JSON.stringify({ page: 'all', ...(me ? { author: me } : {}), ...params })
        const kept = threads.current
        if ((now.session.state as { gesture?: boolean } | null)?.gesture === true && kept?.key === key) return kept.answer as R
        try {
          const answer = JSON.parse(await doc.invoke<string>('query', 'comments', key)) as R
          threads.current = { key, answer }
          return answer
        } catch {
          return null
        }
      },
    [],
  )
  const editor = useMemo(() => {
    const plain = async (id: string, params?: Record<string, unknown>) => {
      // Commands the editor shows a dialog for, or runs itself (the menus package).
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
    return { ...base, query, run: (id: string, params?: Record<string, unknown>) => clipboardCommand(id, params) ?? plain(id, params) }
  }, [base, query])
  const tools = useEngineTools(session.tool, session.doc != null, session.change, {
    initial: 'move',
    hostTools: HOST_TOOLS,
    onDialog: (name, params) => dispatchUiRequests([{ kind: name, data: params }]),
    // The engine's overlays in the upstream editor's style (canvas/engineOverlays.ts).
    overlayStyle: DESIGN_OVERLAY_STYLE,
    drawOverlay: drawDesignOverlay,
    keepsDragSamples,
  })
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
      // The engine's view (for View commands, chrome and hit tests); never an edit.
      void engine?.invoke('setViewport', next.x, next.y, next.width, next.height, next.zoom).catch(() => undefined)
    },
    [canvas, engine],
  )
  // The same elements after every engine answer (this component renders again for each, with
  // kit-editor's new session): the editor's own components render again only for what they read
  // (DesignKitProvider's context, `useTools`, `useView`), not for every hover and drag sample.
  const content = useMemo(
    () => (
      <>
        <Frame canvas={canvas} onView={onView} />
        <LibraryFiles />
      </>
    ),
    [onView],
  )

  return (
    <KitEditorProvider editor={editor} tools={tools}>
      <DesignKitProvider editor={editor} inspect={inspect} strings={strings} canvas={canvas} view={view} tools={tools} ui={ui}>
        {content}
      </DesignKitProvider>
    </KitEditorProvider>
  )
}

/** Commands whose keys the frame does not bind (keymap.ts `NOT_OFFERED`: the keyboard marquee). */
const notOffered = (id: string) => NOT_OFFERED.has(id)

function Frame({ canvas, onView }: { canvas: React.RefObject<KitCanvasHandle | null>; onView: (view: KitCanvasView) => void }) {
  const designKit = useDesignKit()
  // The top bar's menus are the main menu's (the menus package), so both agree.
  const tabs = useMenuTabs()
  // The frame's own keys, before its command shortcuts: the shell's, then every binding's second keys.
  const keymap = useKeymap()
  const exportOptions = useExportOptions()
  const commentOptions = useCommentOptions()
  // The status bar's zoom control shows the canvas's zoom.
  const zoom = useView()?.zoom ?? null
  useCededOffMac(keymap)
  return (
    <EditorFrame
      tabs={tabs}
      defaultTab={DEFAULT_MENU}
      canvas={canvas}
      zoom={zoom}
      hiddenCommands={notOffered}
      exportOptions={exportOptions}
      commentOptions={commentOptions}
      zoomControl={{ onActualSize: () => void designKit.viewTo('view.zoom100') }}
      onKeyDown={(event) => shellKeyDown(designKit, event) || keymapKeyDown(designKit, keymap, event)}
    >
      <Shell onView={onView} />
    </EditorFrame>
  )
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
  const selected = designKit.inspect.selection.length > 0
  return useMemo<ExportOptions>(
    () => ({
      scopes: [
        { id: 'selection', label: t('Selection'), formats: PICTURES, disabled: !selected, params: () => ({ ids: latest.current.inspect.selection.map(String) }) },
        { id: 'page', label: t('This page'), formats: PICTURES, params: () => ({ ids: [String(latest.current.inspect.page)] }) },
        { id: 'frames', label: t('Frames'), formats: PICTURES, range: true },
      ],
      defaultScope: 'selection',
      fields: {
        assets: null,
        exportSettings: null,
        zip: null,
        suffix: null,
        page: null,
        size: null,
        contentsOnly: { label: t('Contents only') },
        includeBoundingBox: { label: t('Include bounding box') },
        svgOutlineText: { label: t('Outline text') },
        svgSimplifyStroke: { label: t('Simplify stroke') },
        svgIdAttribute: { label: t('Include id attribute') },
        vdCompat: { label: t('Compatibility') },
        bleed: { kind: 'number', label: t('Bleed'), min: 0, max: 144, unit: 'pt' },
        cropMarks: { label: t('Crop marks') },
        bleedMarks: { label: t('Bleed marks') },
        cmyk: { label: t('CMYK colour') },
      },
      formatLabels: { webp: 'WebP', xml: 'XML (Android Vector Drawable)', fig: '.fig (experimental)' },
      run: (params, { editor }) => runExport(editor, params, documentBase(editor)),
    }),
    [selected, t],
  )
}

/**
 * The comments' data for the frame (KitCommon CM-C): a new thread goes on the first selected
 * layer, named by the layer; the panel shows the open threads first, as the kit's did.
 */
function useCommentOptions(): CommentsOptions {
  const designKit = useDesignKit()
  const latest = useRef(designKit)
  latest.current = designKit
  return useMemo<CommentsOptions>(
    () => ({
      selectionAnchor: async (): Promise<CommentAnchor | null> => {
        const kit = latest.current
        const first = kit.inspect.selection[0]
        if (first === undefined) return null
        const node = await kit.query<{ name?: string }>('node', { id: first }).catch(() => null)
        return { ids: [String(first)], page: String(kit.inspect.page), ...(node?.name ? { label: node.name } : {}) }
      },
      defaultFilter: 'open',
    }),
    [],
  )
}

/** The frame's shared keys off the Mac, and the key a binding of the kit's keymap writes for each. */
const SHARED_OFF_MAC: ReadonlyArray<[string, string]> = [
  ['Cmd+Alt+M', 'Ctrl+Alt+M'],
  ['Cmd+Shift+E', 'Ctrl+Shift+E'],
  ['Cmd+P', 'Ctrl+P'],
  ['Cmd+Alt+F', 'Ctrl+Alt+F'],
  ['Cmd+H', 'Ctrl+H'],
  ['Cmd+Shift+P', 'Ctrl+Shift+P'],
]

/**
 * Off the Mac, a binding of the kit's keymap may hold a shared key that the command list (the Mac's
 * keys) does not show (Use as mask's Ctrl+Alt+M): the shell gives it to the binding
 * (`sharedKeyOffMac`), and the frame's root names it with the keys the kit keeps
 * (`data-ceded-keys`, KitCommon CM-T4).
 */
function useCededOffMac(keymap: { bindings: ReadonlyArray<{ keys: readonly string[] }> }) {
  useLayoutEffect(() => {
    if (isMac()) return
    const root = document.querySelector<HTMLElement>('.kui-app')
    if (!root) return
    const held = SHARED_OFF_MAC.filter(([, key]) => keymap.bindings.some((binding) => binding.keys.includes(key))).map(([shared]) => shared)
    const named = new Set((root.dataset.cededKeys ?? '').split(' ').filter(Boolean))
    if (held.every((key) => named.has(key))) return
    for (const key of held) named.add(key)
    root.dataset.cededKeys = [...named].join(' ')
  })
}
