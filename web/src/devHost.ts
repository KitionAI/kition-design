/** The development host (dev.html): opens `public/sample/Sample.kdesign`, or a file chosen in the page. */
import { startDevHost } from '@kition/base/dev-host'

startDevHost({ sample: './sample/Sample.kdesign' })
