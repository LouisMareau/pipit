# Deploying the web app

The app is static files: anything that serves `build/web` works. Two free options.

## GitHub Pages (built in)

`.github/workflows/deploy.yml` builds and publishes on every push to `main`. It also republishes when a player's entry changes, to bring [the game lists](#the-game-lists) up to date.

1. Push the repository to GitHub.
2. In the repository: **Settings → Pages → Build and deployment → Source: GitHub Actions**.
3. For the game lists: keep **Issues** switched on (**Settings → General → Features**), and create two labels under **Issues → Labels**: `game report`, which the entry form puts on each entry, and `not listed`, which [takes an entry off the lists](game-list.md#removing-an-entry).
4. Push to `main` (or run the workflow from the Actions tab).

The app appears at `https://<user>.github.io/<repo>/`. The workflow sets `PIPIT_BASE`
to `/<repo>/` so asset paths and the PWA scope match. With a custom domain or a
`<user>.github.io` repository, set `PIPIT_BASE` to `/` instead.

### The game lists

The site holds the app, its [list page](game-list.md#the-list-page) in `games/` and, in `list/`, [one list per console](game-list.md#files-and-fields). The lists are never stored: every publish makes them afresh from all the repository's issues, open and closed, and from [the record of repaired games](game-list.md#recording-a-repair), `repairs.txt`. A publish replaces the whole site, so one job does it, always with both, and neither an app update nor a list update wipes the other.

**What starts a run:** a push to `main`; an issue being opened, edited, deleted, transferred, labelled or unlabelled; and **Run workflow** by hand. Closing or reopening an issue starts none.

| Job | Runs | Does |
|---|---|---|
| `check` | for an issue | looks for a kept app build |
| `build` | for a push or by hand, or when no build is kept | builds the app and keeps `build/web` as the artifact `pipit-app` for 90 days |
| `publish` | unless a job before it failed | takes the newest kept build, adds the lists, deploys |

- **An entry does not rebuild the app**, unless no build is kept: the first time, or after 90 days without a push (sooner if the repository's settings keep artifacts for less). Then it builds `main` once.
- **One publish at a time**, and a running one is never cut off. With several entries at once, a waiting run may be replaced by a newer one and shows as cancelled; nothing is lost, as each publish reads everything.
- **If a run fails** (the build, or reading the issues from GitHub), the site stays as it was. A half-read list is never published. Start the workflow again with **Run workflow**.
- **Permissions:** only `publish` can write to Pages, and it can only read issues. Entry text is strangers' text: it never appears in the workflow file, a command or a file name, and only ends up inside the JSON files.
- **Cost:** standard runners and Pages are free for a public repository. One publish asks GitHub once per 100 issues and pull requests, out of 1,000 requests an hour.

**By hand on your own computer**, to read the real issues into a folder that holds a built app (from `web/`, Node 22.18 or later): set `GITHUB_REPOSITORY` to `owner/name` and `GITHUB_TOKEN` to a token that can read its issues, then run `npm run site-list -- --github ../build/web`. It only reads from GitHub and publishes nothing. For made-up issues and no token, see [web/README.md](../web/README.md#the-game-lists).

**In a fork**, the workflow publishes the fork's own issues. The app's **Open on GitHub** still sends to `LouisMareau/pipit` (`web/src/features/gamelist/github.ts`), so a fork's lists stay empty unless you change that address or people file the form in the fork. A fork's website shows the fork's own lists; its desktop app reads the lists at `PUBLISHED_SITE` (`web/src/features/gamelist/address.ts`), which is Louis's site until you change it. GitHub switches Issues off in new forks; the lists are then empty and the app still publishes. A fork may also need its workflows enabled in the Actions tab.

**Not yet proven on GitHub:** the workflow has not run there. The scripts and the app build were run locally. The first push shows whether GitHub accepts the job conditions and permissions, finds the kept build, lets an issue run deploy, and sends an entry in the shape the reader expects.

## Cloudflare Pages

Connect the repository in the Cloudflare dashboard with:

- Build command: `npm ci --prefix web && npm run build --prefix web`
- Build output directory: `build/web`
- Environment: Rust and `wasm-bindgen-cli` are needed, so use the Cloudflare
  "V2" build system with `RUST_VERSION` set, and add
  `cargo install wasm-bindgen-cli --version <version from Cargo.lock>` to the build
  command. Alternatively build in GitHub Actions and publish `build/web` with
  `cloudflare/wrangler-action` (`wrangler pages deploy build/web`).

Cloudflare serves from the domain root, so no `PIPIT_BASE` is needed.

The build command above makes the app only: a Cloudflare site has the list page but no game lists for it to show, so its library shows no lights either, and new entries do not update it.

## What to keep in mind

- ROMs are never part of the deployment. Users add their own files; everything stays
  in their browser storage.
- The service worker precaches the app, so it keeps working offline after the first
  visit and updates itself on the next load after a deploy.
- A custom domain is nicer for installation prompts and bookmarks, but not required.
