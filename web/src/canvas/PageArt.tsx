/** A page as the engine draws it, on the canvas and small in the strip of pages. */
import { memo, useMemo, useSyncExternalStore } from 'react'
import { usePageView, type Art } from '../design/pages'
import type { Size } from '../design/model'
import { useVisual } from '../visual'

/** One layer; drawn again when it looks different, or a picture of it has come. */
const LayerArt = memo(function LayerArt({ id, art, seen }: { id: string; art: Art; seen: number }) {
  const { pictures } = useVisual()
  // `seen` tells that an address is there which was not.
  const html = useMemo(() => ({ __html: pictures.shown(art.svg) }), [art, pictures, seen])
  return <g data-layer={id} dangerouslySetInnerHTML={html} />
})

export function PageArt({ page, size, width, height }: { page: string; size: Size; width: number; height: number }) {
  const { views, pictures } = useVisual()
  const view = usePageView(views, page)
  const seen = useSyncExternalStore(pictures.subscribe, pictures.now)
  const drawn = view?.size ?? size
  const background = useMemo(() => ({ __html: view ? pictures.shown(view.background) : '' }), [pictures, seen, view])
  return (
    <svg className="visual-page-art" data-page={page} data-drawn={view !== null} viewBox={`0 0 ${drawn.width} ${drawn.height}`} width={width} height={height} preserveAspectRatio="none" aria-hidden>
      <g dangerouslySetInnerHTML={background} />
      {view?.order.map((id) => {
        const art = view.layers.get(id)
        return art ? <LayerArt key={id} id={id} art={art} seen={seen} /> : null
      })}
    </svg>
  )
}
