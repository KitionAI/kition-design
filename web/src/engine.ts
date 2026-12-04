import type { KitModuleManifest } from '@kition/sdk/editor'

/**
 * Faces the web build does not embed, from the package's own `fonts/` folder (build-engine.sh
 * copies them from kition-fonts): Droid Sans Fallback for Chinese and Japanese text (never Noto
 * CJK or Source Han).
 */
export const ENGINE_FONTS = ['DroidSansFallbackFull.ttf']

/**
 * The commands that write only comment threads (`kit.json` `collaboration.comments.commands`): a
 * person who may only comment runs them on a read-only design.
 */
export const COMMENT_COMMANDS = ['comment.add', 'comment.reply', 'comment.edit', 'comment.react', 'comment.resolve', 'comment.move', 'comment.delete'] as const

/** The engine, from this package's own folder. */
export function engineManifest(viewer = false): KitModuleManifest {
  return {
    kitId: 'kit.design',
    base: new URL('./engine/', document.baseURI).href,
    module: 'kition_design_kit',
    documentClass: 'DesignDocument',
    ...(viewer ? { setup: [{ method: 'enterViewer', args: [] }] } : {}),
    fonts: ENGINE_FONTS.map((file) => new URL(`./fonts/${file}`, document.baseURI).href),
    commentCommands: COMMENT_COMMANDS,
  }
}
