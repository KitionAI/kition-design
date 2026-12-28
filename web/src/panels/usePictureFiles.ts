/** Asks the person for picture files: through the host, which knows their folders, or with the browser's own dialog. */
import { useCallback } from 'react'
import { useHostPick } from '@kition/sdk/editor'
import { openFileChooser } from '@kition/tessera/ui'
import { readFiles, type PictureFile } from '../view/add'

/** The files the kit reads. */
const PICTURES = ['png', 'jpg', 'jpeg', 'gif', 'webp']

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
