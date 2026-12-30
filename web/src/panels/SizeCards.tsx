/** Sizes to choose from, by what they are for, each drawn in its proportions. */
import { PRESETS, SCENES, type Preset } from '../design/sizes'
import { sizeName, type Size } from '../design/model'
import { useDesign } from '../openDesign'

export function SizeCards({ chosen, off = [], onPick }: { chosen: readonly string[]; off?: readonly Size[]; onPick: (preset: Preset) => void }) {
  const { t } = useDesign()
  return (
    <>
      {SCENES.map((scene) => (
        <section key={scene} className="design-scene" aria-label={t(`scene.${scene}`)}>
          <h3>{t(`scene.${scene}`)}</h3>
          <div className="design-size-cards">
            {PRESETS.filter((preset) => preset.scene === scene).map((preset) => {
              const { name, width, height, paper } = preset
              const scale = 44 / Math.max(width, height)
              const there = off.some((size) => size.width === width && size.height === height)
              return (
                <button key={name} type="button" className="design-size-card" aria-pressed={chosen.includes(name)} disabled={there} onClick={() => onPick(preset)} data-testid={`design-size-${name}`}>
                  <span className="design-size-shape">
                    <span style={{ width: Math.max(8, width * scale), height: Math.max(8, height * scale) }} />
                  </span>
                  <span className="design-size-name">{t(`size.${name}`)}</span>
                  <span className="design-page-size">{there ? t('sizes.there') : paper ? `${sizeName(paper)} mm` : sizeName(preset)}</span>
                </button>
              )
            })}
          </div>
        </section>
      ))}
    </>
  )
}
