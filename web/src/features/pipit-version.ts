/** Filled in by vite.config.ts when the app is built. */
declare const __PIPIT_VERSION__: string;

/**
 * The version of this build, the same in the browser and the desktop app. It
 * is apart from version.ts, whose rules Node also runs, without a build.
 */
export const PIPIT_VERSION: string = __PIPIT_VERSION__;
