/** Ties the engine's commands to what is chosen: from a menu, a key or the palette they come without parameters. */
import { useEffect, useRef } from 'react'
import { useKitEditor } from '@kition/base/editor'
import type { PictureAssets } from './pictures/assets'
import { ORDERS, copyChosen, deleteChosen, duplicateChosen, groupChosen, pasteText, reorderChosen, ungroupChosen } from './view/actions'
import { activePage, addFiles, addPictures, importPages, readFiles } from './view/add'
import type { Tool } from './view/view'
import { useDesign } from './openDesign'
import { useImportFile, usePictureFiles } from './panels/usePictureFiles'

/** Whether a field has the keyboard: the clipboard is its own then. */
const inField = (event: Event): boolean => event.target instanceof HTMLElement && event.target.closest('input, textarea, select, [contenteditable="true"]') !== null

export function Bindings({ assets }: { assets: PictureAssets | null }) {
  const { opens } = useKitEditor()
  const openDesign = useDesign()
  const ask = usePictureFiles()
  const askImport = useImportFile()
  const latest = useRef({ openDesign, ask, askImport, assets })
  latest.current = { openDesign, ask, askImport, assets }

  useEffect(() => {
    const now = () => latest.current.openDesign
    const tool = (name: Tool) => () => now().view.set({ tool: name, editing: null })
    const picture = async () => {
      const files = await latest.current.ask(true)
      if (files.length) await addPictures(now(), latest.current.assets, files)
    }
    const bring = async () => {
      const file = await latest.current.askImport()
      if (file) await importPages(now(), file)
    }
    const adapt = () => {
      const page = activePage(now())
      if (page) now().view.set({ sizes: { kind: 'adapt', page: page.source ?? page.id } })
    }
    const all: [string, () => void][] = [
      ['edit.delete', () => void deleteChosen(now())],
      ['edit.duplicate', () => void duplicateChosen(now())],
      ['arrange.group', () => void groupChosen(now())],
      ['arrange.ungroup', () => void ungroupChosen(now())],
      ...ORDERS.map((order): [string, () => void] => [`arrange.${order}`, () => void reorderChosen(now(), order)]),
      ['text.add', tool('text')],
      ['shape.add', tool('shape.rect')],
      ['frame.add', tool('frame')],
      ['code.add', tool('code')],
      ['image.add', () => void picture()],
      ['file.import', () => void bring()],
      ['page.insert', () => now().view.set({ sizes: { kind: 'insert' } })],
      ['page.adapt', adapt],
    ]
    const ends = all.map(([command, open]) => opens(command, open))
    return () => ends.forEach((end) => end())
  }, [opens])

  // The clipboard's own events, which carry files and ask nobody for leave.
  useEffect(() => {
    const copy = (event: ClipboardEvent) => {
      if (inField(event) || event.defaultPrevented || !document.getSelection()?.isCollapsed) return
      const text = copyChosen(latest.current.openDesign)
      if (text === null) return
      event.clipboardData?.setData('text/plain', text)
      event.preventDefault()
    }
    const paste = (event: ClipboardEvent) => {
      const { openDesign: now, assets: held } = latest.current
      if (inField(event) || event.defaultPrevented || now.readOnly || now.view.get().sizes) return
      const files = [...(event.clipboardData?.files ?? [])]
      const text = event.clipboardData?.getData('text/plain') ?? ''
      if (!files.length && !text) return
      event.preventDefault()
      void (files.length ? readFiles(files).then((read) => addFiles(now, held, read)) : pasteText(now, text))
    }
    // WebKit sends `copy` and `paste` where nothing is selected only when these are taken.
    const take = (event: Event) => {
      if (!inField(event) && (event.type === 'beforepaste' || latest.current.openDesign.view.get().selected.length)) event.preventDefault()
    }
    window.addEventListener('copy', copy)
    window.addEventListener('paste', paste)
    window.addEventListener('beforecopy', take)
    window.addEventListener('beforepaste', take)
    return () => {
      window.removeEventListener('copy', copy)
      window.removeEventListener('paste', paste)
      window.removeEventListener('beforecopy', take)
      window.removeEventListener('beforepaste', take)
    }
  }, [])
  return null
}
