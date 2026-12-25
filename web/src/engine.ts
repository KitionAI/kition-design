import type { KitModuleManifest } from '@kition/sdk/editor'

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
    locked: true,
    ...(viewer ? { setup: [{ method: 'enterViewer', args: [] }] } : {}),
    commentCommands: COMMENT_COMMANDS,
  }
}
