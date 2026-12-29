import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import { VitePWA } from "vite-plugin-pwa";
import { LIST_PATH, pagePath } from "./src/features/gamelist/address";
import { buildVersion, type Commit } from "./src/features/version";

// The WebAssembly bindings are generated into build/wasm by scripts/build-wasm.mjs;
// the app imports them through the `@wasm` alias so nothing generated lives in src/.
const wasmDir = fileURLToPath(new URL("../build/wasm", import.meta.url));

// Where the app is served from. "/" for a domain root (Cloudflare Pages, a custom
// domain); "/<repo>/" for a GitHub Pages project site. Set by the deploy workflow.
const base = process.env.PIPIT_BASE ?? "/";

// The release; every build of it is told apart by what `buildVersion` adds.
const release = (JSON.parse(readFileSync(new URL("package.json", import.meta.url), "utf8")) as { version: string }).version;

/** The commit being built, or null where git or its history is missing (a source archive). */
function headCommit(): Commit | null {
  const git = (...args: string[]) =>
    execFileSync("git", args, { cwd: fileURLToPath(new URL(".", import.meta.url)), encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
  try {
    return {
      hash: git("rev-parse", "HEAD"),
      time: Number(git("log", "-1", "--no-show-signature", "--format=%ct")) * 1000,
      // Untracked files do not count: notes beside the source are not in the
      // build, and a new source file is only once a tracked one uses it.
      dirty: git("status", "--porcelain", "--untracked-files=no") !== "",
    };
  } catch {
    return null;
  }
}

export default defineConfig({
  base,
  define: {
    __PIPIT_VERSION__: JSON.stringify(buildVersion(release, headCommit(), Date.now())),
  },
  resolve: {
    alias: { "@wasm": wasmDir },
  },
  server: {
    fs: { allow: [".", "../build/wasm"] },
  },
  build: {
    outDir: "../build/web",
    emptyOutDir: true,
    target: "es2022",
    rollupOptions: {
      // Three pages: the app, the public game lists, which load nothing of the emulator,
      // and one that measures the speed of a device.
      input: ["index.html", "games/index.html", "bench.html"].map((page) => fileURLToPath(new URL(page, import.meta.url))),
    },
  },
  worker: {
    format: "es",
  },
  plugins: [
    VitePWA({
      registerType: "autoUpdate",
      includeAssets: ["icons/icon.svg", "audio-worklet.js"],
      manifest: {
        name: "Pipit",
        short_name: "Pipit",
        description: "A clean, free Game Boy Advance emulator",
        theme_color: "#14161c",
        background_color: "#14161c",
        display: "standalone",
        orientation: "any",
        start_url: base,
        scope: base,
        icons: [
          { src: "icons/icon-192.png", sizes: "192x192", type: "image/png" },
          { src: "icons/icon-512.png", sizes: "512x512", type: "image/png" },
          { src: "icons/icon-512.png", sizes: "512x512", type: "image/png", purpose: "maskable" },
        ],
      },
      workbox: {
        globPatterns: ["**/*.{js,css,html,wasm,png,svg,woff2}"],
        maximumFileSizeToCacheInBytes: 8 * 1024 * 1024,
        // The game lists are published beside the app and change without it, so
        // they are not stored, nor answered with the app when opened as a page.
        // Their page is stored like the app, and must not be answered with it.
        // Nor must the downloads the deploy workflow puts in demos/.
        navigateFallbackDenylist: [LIST_PATH, pagePath(base), /\/demos\//],
        // Without its last slash the page's address is not a stored one, and
        // offline no server adds the slash. Both functions are copied into the
        // service worker as text, so they can use nothing from this file.
        runtimeCaching: [
          {
            urlPattern: ({ request, sameOrigin, url }) => sameOrigin && request.mode === "navigate" && url.pathname.endsWith("/games"),
            handler: async ({ url }) => Response.redirect(`${url.pathname}/${url.search}${url.hash}`),
          },
        ],
      },
    }),
  ],
});
