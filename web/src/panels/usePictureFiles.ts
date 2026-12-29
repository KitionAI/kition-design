/** Asks the person for files: through the host, which knows their folders, or with the browser's own dialog. */
import { useCallback } from 'react'
import { useHostPick } from '@kition/base/editor'
import { openFileChooser } from '@kition/tessera/ui'
import { readFiles, type PictureFile } from '../view/add'

/** The files the kit reads. */
const PICTURES = ['png', 'jpg', 'jpeg', 'gif', 'webp']
const IMPORTS = ['svg', 'pdf', 'ai', ...PICTURES]

export function usePictureFiles(): (several: boolean) => Promise<PictureFile[]> {
  const { can, pick } = useHostPick()
  return useCallback(
    async (several) => {
      if (!can) return readFiles(await openFileChooser({ accept: 'image/png,image/jpeg,image/webp,image/gif', multiple: several }))
      const file = await pick('image', PICTURES)
      return file ? [{ name: file.name, bytes: new Uint8Array(file.bytes) }] : []
    },
    [can, pick],
  )
}

/** Asks for a file to bring in; `null` when the person thinks better of it. */
export function useImportFile(): () => Promise<PictureFile | null> {
  const { can, pick } = useHostPick()
  return useCallback(async () => {
    if (!can) return (await readFiles(await openFileChooser({ accept: IMPORTS.map((name) => `.${name}`).join(','), multiple: false })))[0] ?? null
    const file = await pick('import', IMPORTS)
    return file ? { name: file.name, bytes: new Uint8Array(file.bytes) } : null
  }, [can, pick])
}
