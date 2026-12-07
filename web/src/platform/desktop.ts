// The desktop app (the Tauri shell) loads the same files as the website, so it
// is told apart at run time. Tauri v2 always injects `__TAURI_INTERNALS__` into
// its webview; `__TAURI__` only appears with `withGlobalTauri`, which is off.

/** True only inside the desktop app; false in a browser, on a phone and in the installed PWA. */
export function isDesktop(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}
