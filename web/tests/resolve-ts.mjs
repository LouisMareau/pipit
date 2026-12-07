// Lets `node --test` load the app's TypeScript modules as they are: Node
// strips the types itself, and this resolves the extension-less imports the
// sources use (`../types`) to their `.ts` files. Only pure modules (no DOM,
// no Vite features) can be tested this way.

import { registerHooks } from "node:module";

registerHooks({
  resolve(specifier, context, next) {
    if (/^\.\.?\//.test(specifier) && !/\.[cm]?[jt]s$/.test(specifier)) {
      try {
        return next(`${specifier}.ts`, context);
      } catch {
        // Not a TypeScript file: resolve as written.
      }
    }
    return next(specifier, context);
  },
});
