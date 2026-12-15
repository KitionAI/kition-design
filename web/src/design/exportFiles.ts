/**
 * File output through the one export command (KitCommon 1.0, CM-F): the files `file.export`
 * answers, for the editor frame's export dialog (`exportOptions.run`) and for the Design and Dev
 * panels' Export buttons, which export the layers' own export settings and assets through the same
 * command; the files go beside the document with the shared notice ("Exported {name}").
 */
import { toast } from '@kition/tessera/ui'
import type { ExportedFile, KitEditor } from '@kition/sdk/editor'
import { fromBase64 } from '../menus/invoke'

/** What `file.export` answers: one file's `data`, or `files` (one per layer), each with its `data`. */
type Answer = { format?: string; data?: string; files?: Array<{ name?: string; data?: string }> }

const MIME: Record<string, string> = { png: 'image/png', jpg: 'image/jpeg', webp: 'image/webp', svg: 'image/svg+xml', pdf: 'application/pdf', xml: 'application/xml', mp4: 'video/mp4' }

/** A file name without folders (a layer named `a/b` exports as `b`). */
const leaf = (name: string) => name.split('/').pop() || name

/** The document's name without its extension. */
export function documentBase(editor: Pick<KitEditor, 'host'>) {
  return (editor.host.init.document.path.split('/').pop() ?? '').replace(/\.[^.]+$/, '') || 'Untitled'
}

/** The files of a `file.export` answer: each of `files`, or the one file (`baseName` and its format's extension). */
export function exportedFiles(answer: Answer | null, baseName: string): ExportedFile[] {
  if (!answer) return []
  if (Array.isArray(answer.files)) {
    return answer.files.flatMap((file) => {
      if (typeof file.data !== 'string' || !file.name) return []
      const extension = file.name.split('.').pop() ?? ''
      return [{ name: leaf(file.name), bytes: fromBase64(file.data), ...(MIME[extension] ? { mime: MIME[extension] } : {}) }]
    })
  }
  if (typeof answer.data !== 'string') return []
  const format = answer.format ?? 'png'
  return [{ name: `${baseName}.${format}`, bytes: fromBase64(answer.data), ...(MIME[format] ? { mime: MIME[format] } : {}) }]
}

/** Runs `file.export` in the engine (the frame's export dialog: `exportOptions.run`). */
export async function runExport(editor: KitEditor, params: Record<string, unknown>, baseName: string): Promise<ExportedFile[]> {
  const text = await editor.session.run('file.export', params)
  if (text === null) throw new Error('the export did not run')
  return exportedFiles(JSON.parse(text) as Answer, baseName)
}

/**
 * Exports through `file.export` with `params` (a layer's export settings, the Inspect tab's
 * assets, one asset) and writes the files beside the document: one notice, "Exported {name}" or
 * "Exported {count} files" (CM-F12). A failure shows its reason.
 */
export async function exportBeside(editor: KitEditor, params: Record<string, unknown>, baseName = documentBase(editor)) {
  try {
    const files = await runExport(editor, params, baseName)
    if (!files.length) throw new Error('the export made no file')
    const folder = editor.host.init.document.path.includes('/') ? editor.host.init.document.path.slice(0, editor.host.init.document.path.lastIndexOf('/') + 1) : ''
    const written: string[] = []
    const { kitFiles } = editor.host
    for (const file of files) {
      if (kitFiles.served) {
        const target = await kitFiles.create(file.name, { mime: file.mime })
        await kitFiles.write(target.handle, file.bytes)
        written.push(target.name)
      } else {
        written.push(await editor.host.exportFile(folder + file.name, file.bytes))
      }
    }
    const name = leaf(written[0] ?? '')
    toast.success(written.length === 1 ? editor.t('exported', { name }) : editor.t('exportedMany', { count: written.length }))
  } catch (error) {
    toast.error(error instanceof Error ? error.message : String(error))
  }
}
