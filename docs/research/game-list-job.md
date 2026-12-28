# The game list job: design

Date: 2026-12-28. Card F-363. Nothing here is built or run.

## Question

How a GitHub job turns the entries players send into one list per console and publishes it beside the app: reading a sent form, dropping links and removed entries, the events that rebuild the list, publishing so that neither an app deploy nor a list run wipes the other, the published files, permissions and limits.

## Answer in one paragraph

**The list is never stored: it is rebuilt from the issues at every publish, so only the app build has to be kept.** `deploy.yml` also runs on issue events. An app run builds as today and keeps `build/web` as an artifact named `pipit-app` for 90 days; one `publish` job, the only one that deploys, takes the newest kept build, reads every issue, writes `list/gbc.json`, `list/gba.json` and `list/nds.json` into it and deploys the whole site. A list run skips the Rust build, unless no kept build is left, in which case it builds once. `publish` alone sits in the `pages` concurrency group with `cancel-in-progress: false`, and it reads everything after it starts, so a waiting publish that a newer one replaces loses nothing. Louis removes an entry by adding the label `not listed`, which the sender cannot touch. Entries with links are dropped by the job; a dropped entry counts for nothing and leaves the same account's older one in place. The list holds no account name, id or issue number.

## Findings

### What F-360 and F-361 built

1. **The code matches its two documents, with one superseded part.** `parseEntry`, `cleanLine`, `CAPS`, `Report`, `groupKey`, `summarise`, `LIGHTS`, the fingerprint, the seven fields in `form.ts` and `game-report.yml` (same ids, headings and order) and `Sender` are as `game-report-sending.md` says. `game-entries.md` still describes a grouping key without the fingerprint; its second line says so. <!-- checked: 9f8dd37 | web/src/features/gamelist/entry.ts, web/src/features/gamelist/rules.ts, web/src/features/gamelist/form.ts, web/src/features/gamelist/github.ts, web/src/features/sender.ts, .github/ISSUE_TEMPLATE/game-report.yml -->
2. **Not built, as expected:** nothing reads an entry back (contract 4 of `game-report-sending.md`), and there is no F-362 report field. `summarise` returns counts and the light only. <!-- checked: 9f8dd37 | web/src/features/gamelist/rules.ts, web/scripts/game-lights.mjs -->
3. **A trap for F-362:** the reader takes everything after "In your own words" as the player's line, so a new form field must go **before** it, and the reader must treat that field as optional. A field added after it would end up inside the line.
4. `deploy.yml` deploys the whole `build/web`, with a workflow-level `concurrency: pages` and `cancel-in-progress: true`, and `upload-pages-artifact@v3`. <!-- checked: 9f8dd37 | .github/workflows/deploy.yml -->
5. The service worker precaches `js,css,html,wasm,png,svg,woff2`, so JSON is not precached. vite-plugin-pwa sets `navigateFallback: 'index.html'` by default (<https://raw.githubusercontent.com/vite-pwa/vite-plugin-pwa/main/src/options.ts>), so inference: **opening `<site>/list/gba.json` in a browser that has Pipit installed would show the app**, not the file. <!-- checked: 9f8dd37 | web/vite.config.ts -->

### GitHub: entries

6. **Body of a sent form.** Markdown elements are "not submitted", and `render` formats the text "into a codeblock" ([form schema](https://docs.github.com/en/communities/using-templates-to-encourage-useful-issues-and-pull-requests/syntax-for-githubs-form-schema)). The `### heading`, blank line, value, `_No response_` shape comes from `issue-ops/parser`'s README, not from GitHub. No real entry has been seen.
7. **Listing issues** (`GET /repos/{owner}/{repo}/issues`): only open ones unless `state=all`; at most 100 a page; "every pull request an issue", told apart by the `pull_request` key; `user` and `body` can be null; `user.id`, `number`, `created_at` and `labels` (strings or objects) are there ([REST issues](https://docs.github.com/en/rest/issues/issues)). The next page is the `rel="next"` URL of the `link` header, which is omitted when one page is enough ([pagination](https://docs.github.com/en/rest/using-the-rest-api/using-pagination-in-the-rest-api)). It needs the `issues: read` permission ([permissions](https://docs.github.com/en/rest/authentication/permissions-required-for-github-apps), read through a summary).
8. **Deleted accounts.** Their issues stay and "become associated with the ghost user" ([account management](https://docs.github.com/en/account-and-profile/concepts/account-management)). `ghost` has id `10137` (<https://api.github.com/users/ghost>). All deleted accounts would count as one account.
9. **Who can do what** ([roles](https://docs.github.com/en/organizations/managing-user-access-to-your-organizations-repositories/managing-repository-roles/repository-roles-for-an-organization)): applying or dismissing labels needs Triage or above; anyone may close and reopen the issues they closed themselves; only admins delete issues, and in a personal repository only its owner. The roles page is about organization repositories; that the same holds for labels in Louis's personal repository is my inference.

### GitHub: events, concurrency, publishing

10. **`issues` activity types** include `opened`, `edited`, `deleted`, `transferred`, `closed`, `reopened`, `labeled`, `unlabeled`. The run uses the workflow file, commit and ref of the default branch ([events](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows)). Events made with `GITHUB_TOKEN` start no runs, except `workflow_dispatch` and `repository_dispatch`.
11. **Concurrency** ([docs](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency)): one running per group; by default one pending, and "any existing `pending` job or workflow in the same concurrency group will be canceled" by a newer one. It can be set per job. Order is not guaranteed. A `queue: max` key now keeps up to 100 pending; this design does not need it.
12. **Artifacts.** `upload-artifact` keeps them 90 days by default, the maximum unless the repository settings say otherwise; `overwrite` is off by default. `upload-pages-artifact` keeps its own for **1 day**, so it cannot be the stored build ([upload-artifact](https://raw.githubusercontent.com/actions/upload-artifact/main/README.md), [upload-pages-artifact](https://raw.githubusercontent.com/actions/upload-pages-artifact/main/action.yml)). Another run's artifact is downloaded with `download-artifact`'s `run-id` and `github-token`, with `actions: read` ([download-artifact](https://raw.githubusercontent.com/actions/download-artifact/main/README.md)). `GET /repos/{owner}/{repo}/actions/artifacts?name=` lists them with `id`, `created_at`, `expired` and `workflow_run { id, repository_id, head_repository_id, head_branch }` ([REST artifacts](https://docs.github.com/en/rest/actions/artifacts)). Its order is not documented.
13. **Permissions.** Once one is listed, all others are `none` ([workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax)). `deploy-pages` needs `pages: write` and `id-token: write` and the `github-pages` environment ([deploy-pages](https://raw.githubusercontent.com/actions/deploy-pages/main/README.md)).
14. **Pinning and injection** ([secure use](https://docs.github.com/en/actions/reference/security/secure-use)): "Pin actions to a full-length commit SHA"; never put untrusted `${{ }}` values into `run:`.
15. **Free-tier limits:** standard runners are free in public repositories ([billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions)); Pages: 1 GB site, soft 100 GB a month, a deployment times out after 10 minutes, and the soft 10 builds an hour does not apply to custom Actions workflows ([Pages limits](https://docs.github.com/en/pages/getting-started-with-github-pages/github-pages-limits)); `GITHUB_TOKEN` has 1,000 API requests an hour per repository, answered with 403 or 429 past it ([rate limits](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api)).

## Contracts

### 1. From issue to report

New pure files in `web/src/features/gamelist/` (no DOM, network or `node:` imports): `issue.ts` (issue to report), `links.ts` (link test), `list.ts` (reports to the three files).

An issue from the API is judged in this order; each dropped one is counted under one reason:

| Test | Reason |
|---|---|
| has a `pull_request` key, or `body` is not a string, or the first non-blank line is not `### Console` | not an entry |
| a label (string, or object's `name`) is `not listed`, ignoring case | removed |
| `user` is null, or `user.id` is `10137` | no account |
| a heading is missing, a wording is unknown, or `parseEntry` refuses it | broken |
| name, number or line holds a link | link |

- `account` = `user.id`, `at` = `created_at`, `seq` = `number`. Nothing of these comes from the body or title. Title, state and the `game report` label are ignored, so a missing label or a closed issue changes nothing.
- Read the body as contract 4 of `game-report-sending.md` says: CRLF to LF; `### <heading>` whole lines, the first match of each after the previous one, in the order of `FIELDS`; the line is everything after the last heading; take off one surrounding code fence; `_No response_` (or an empty fence) is empty; map console and answer with `fromWords`.
- One `try` around each issue: an unforeseen error counts as broken and never stops the list.

### 2. Links

Run on the **uncut** name, number and line as read from the body, so a link past character 200 still drops the entry. First normalise a copy: NFKC, remove `\p{Cf}`, lower case, `。` to `.`, then `[.]`, `(.)`, `{.}`, `[dot]`, `(dot)`, `{dot}` (spaces around allowed) to `.`, and ` dot ` to `.` when a listed ending follows. It is a link when any of these is found:

- `://`
- `mailto:` or `magnet:` followed by a non-space
- `www.` followed by a letter or digit
- a host with a path: `[a-z0-9-]\.[a-z]{2,24}/`
- a bare domain: `[a-z0-9-]\.(com|net|org|io|gg|xyz|info|biz|app|dev|site|online|top|link|club|shop|page|cc|ly|ru|cn|tk)` not followed by a letter, digit or `-`
- four dot-separated numbers followed by `/` or `:` and a digit

Each pattern looks at a fixed amount around a `.` or `:`, so a 65,000-character body cannot stall it: keep it that way (no `(label\.)+`). Not caught, on purpose: `example . com` with spaces, other endings without a path, look-alike letters. Wrongly caught now and then: "Pipit.app". The label of contract 3 covers the misses; a wrong catch can only be fixed by the sender rewording. The `version` is not tested, as it is published only when it is a Pipit version (contract 4).

**A dropped entry does not cancel the same account's older one**, like a malformed one today: it is as if it was never sent. So removing an account's newer "No" brings back its older "Yes".

### 3. Removing an entry, and what rebuilds the list

- **Louis adds the label `not listed` to the issue.** It works on a phone, it is reversible by Louis, and the sender cannot take it off (finding 9), whether they edit, close or reopen. Create the label once. Deleting or renaming the label brings every removed entry back.
- The same account can send a new entry, which counts until labelled too. Blocking the account on GitHub stops that. Deleting the issue also removes it, for good.
- Triggers: `issues: types: [opened, edited, deleted, transferred, labeled, unlabeled]`, plus `push` and `workflow_dispatch`. Not `closed` or `reopened`: the state is ignored. A new entry with its automatic label starts two runs; the group absorbs that. Do not filter on issue content in YAML.

### 4. Published files

`<site>/list/gbc.json`, `list/gba.json`, `list/nds.json`, always all three. For Louis: `https://<user>.github.io/<repo>/list/gba.json`. F-364 and F-365 fetch `${import.meta.env.BASE_URL}list/<console>.json`.

```json
{
  "schema": 1,
  "console": "gba",
  "games": [
    {
      "name": "TOBU",
      "number": "ABCD",
      "fingerprint": "a9993e364706",
      "light": "second",
      "counts": { "yes": 1, "no": 0, "crashed": 0 },
      "answers": [{ "answer": "yes", "at": "2026-12-28T10:00:00Z", "version": "0.1.0+20261226075436.49136f3", "line": "" }]
    }
  ]
}
```

- Games in `summarise`'s order. `light` is a key of `LIGHTS`; names and colours stay in the code.
- `answers` holds the counted answers (each account's latest), newest first, **at most 50 a game**; `counts` cover all of them.
- `version` is `null` when `parseVersion` refuses it (typed by hand, or something else in that field).
- No account name, id or issue number: nobody needs them to read the list, and each leads to a person. Louis finds an entry to remove by searching the issues for its words.
- No build time, so the same issues give the same bytes. Readers ignore fields they do not know, so F-365 can add one for repairs without a new `schema`.
- F-364 has all it shows. F-365 matches with console, name, number and fingerprint through `groupKey`, and compares `version` and `at`. All three files are fetched whatever the library holds.
- Size: about 100 bytes an answer plus the line; 1,000 games with 3 short answers each is under 1 MB.
- `summarise` is extended, not copied: each `GameSummary` gains `answers: { answer, at, version, line }[]` (no account). `npm run lights` keeps printing the same columns.
- Add `navigateFallbackDenylist: [/\/list\//]` to the workbox options (finding 5).

### 5. The command

`web/scripts/game-list.mjs`, npm script `list`, run with `tests/resolve-ts.mjs` like `lights`, no dependency and no `npm ci` needed:

- `npm run list -- <issues.json> <out-dir>`: a file holding an array of issue objects as the API gives them. Sample: `web/tests/fixtures/issues.json`.
- `npm run list -- --github <out-dir>`: repository from `GITHUB_REPOSITORY`, base from `GITHUB_API_URL` (default `https://api.github.com`), token from `GITHUB_TOKEN` only. `state=all&sort=created&direction=asc&per_page=100`, following `rel="next"` only while it stays on the base's origin, so the token goes nowhere else.
- Read every page first, then write all three files. Any other status than 200, a body that is not an array, a network error or a broken JSON page: exit non-zero, write nothing. One exception: 410 (issues switched off, as in a new fork) gives three empty lists with a log note. That GitHub answers 410 here is unverified.
- The log shows counts per reason and issue numbers, never text. Entry text reaches only `JSON.stringify`: no file name, command, output or job summary.

### 6. The workflow

**One workflow, `deploy.yml`, not a second file.** The card's item asks for a new workflow; one file gives one definition of the publishing job, and lets a list run build the app when it has to without any write permission.

Workflow level: `permissions: {}`, no `concurrency`.

| Job | Runs | Needs | Permissions | Concurrency |
|---|---|---|---|---|
| `check` | only on `issues` | | `contents: read`, `actions: read` | none |
| `build` | push, by hand, or `check` found no kept build | `check` | `contents: read` | `pages-build`, cancel in progress unless the event is `issues` |
| `publish` | unless `check` or `build` failed or was cancelled | `check`, `build` | `contents: read`, `issues: read`, `actions: read`, `pages: write`, `id-token: write` | `pages`, **`cancel-in-progress: false`** |

- A skipped job skips its dependants unless their `if` says otherwise, so: `build`: `!cancelled() && (github.event_name != 'issues' || (needs.check.result == 'success' && needs.check.outputs.run_id == ''))`. `publish`: `!cancelled() && needs.check.result != 'failure' && (needs.build.result == 'success' || needs.build.result == 'skipped')`.
- `build` is today's job; it ends with `upload-artifact` (`name: pipit-app`, `path: build/web`, `retention-days: 90`, `overwrite: true` for re-runs, `if-no-files-found: error`) instead of the Pages upload.
- `publish` (`environment: github-pages`): checkout, `setup-node` 22, find the kept build, `download-artifact` with that `run-id` into `build/web`, check `build/web/index.html` exists, remove `build/web/list` if any, `npm run list -- --github ../build/web/list`, `upload-pages-artifact`, `deploy-pages`. No `npm ci`.
- **Finding the kept build** is a small script (`web/scripts/kept-build.mjs`), used by `check` and by `publish`: all pages of `artifacts?name=pipit-app`, keep those not `expired`, with `workflow_run.head_branch == "main"` and `head_repository_id == repository_id` (without this, a pull request from a fork could upload its own `pipit-app` and get it published), take the highest `created_at`, write only the numeric run id to `GITHUB_OUTPUT`. None: empty output in `check`, failure in `publish`.
- `GITHUB_TOKEN` is passed in `env:` to the two script steps and as `github-token` to the download, nowhere else.
- The script that reads untrusted text runs in a job that can deploy. Splitting it off would let an older list be deployed after a newer one, since a per-job lock does not span two jobs. It is accepted: that job runs only the repository's own scripts and GitHub's own actions, and the text is only parsed and written as JSON.

**Pinning.** Every action in `deploy.yml` by full commit SHA, with the tag in a comment. Latest releases read on 2026-12-28 through a fetch helper; **confirm each at `https://api.github.com/repos/<repo>/commits/<tag>` before using it**:

| Action | Tag | Commit |
|---|---|---|
| actions/checkout | v7.0.1 | `3d3c42e5aac5ba805825da76410c181273ba90b1` |
| actions/setup-node | v7.2.0 | `8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce` |
| actions/upload-artifact | v7.0.2 | `cf430e030ddbb5b0abf93d22962f4752f3646cd9` |
| actions/download-artifact | v8.0.2 | `9000827ccba6bdab643e8b6fd33ac0654aef8333` |
| actions/upload-pages-artifact | v5.0.1 | `184611a949513b20f61dfa428290541c8711cfdf` |
| actions/deploy-pages | v5.0.1 | `368f82528645a54fb793d4d04e342629a3f51346` |

`dtolnay/rust-toolchain` and `Swatinem/rust-cache` (in `build` only) get the SHA of what they use today (`master`, `v2`). `ci.yml` is left as it is.

### 7. Publishing cases

| Case | What happens |
|---|---|
| App push | builds, keeps the build, publishes it with a fresh list |
| Entry | publishes the kept build with a fresh list; no Rust |
| Both at once | the two `publish` jobs take turns; each takes the newest kept build and reads the issues after it has the lock |
| Many entries | one publish runs, one waits; a newer one replaces the waiting one and reads everything. Replaced runs show as cancelled |
| A waiting app publish replaced by a list run | the list run takes the app build, which is already kept: the deploy still happens |
| No issues yet | three lists with `games: []` |
| No kept build (first run, or 90 days without a push) | the list run builds `main` once, then publishes |
| App build fails | nothing is published by that run; later entries publish the last good build |
| Issues cannot be read | `publish` fails, the site stays as it was, an app deploy included: run it again by hand |
| Cloudflare Pages | no job runs, there is no list; F-364 shows that it cannot load one |

### 8. Rejected ways of keeping the app

| Way | Why not |
|---|---|
| Release asset | never expires, but the build job needs `contents: write` and a release appears on the project page |
| Data branch holding the build | `contents: write`, and megabytes of WebAssembly in history for every push |
| Download the live site | no permission needed, but the CDN may serve old files right after a deploy and roll the app back |
| Actions cache | evicted when unused (from memory, not checked) |
| List on a data branch, read from `raw.githubusercontent.com` | the simplest, with no Pages clash at all, but the list is then not on Pipit's website, which the card asks for. The fallback if Pages proves awkward |

## Acceptance criteria per slice

### Entries to list (st_12ed134f)

`npm test`, on made-up issues only:

- A body made from `formFields` in the shape of finding 6 reads back to the same entry, with and without CRLF, with `_No response_`, with and without the fence.
- All four lights; a second account turns `second` into `works`; an edited entry (same number and `created_at`, new body) changes the answer; repeated account: later wins.
- `not listed` removes (string and object labels, any case) and the older entry counts again. Pull request, plain bug report, null body, null user, `10137`: dropped, each under its reason.
- Every row of contract 2, including disguises and a link after character 200; `v1.2`, "a.m./p.m.", "e.g.", "Works great.It does" and a Pipit version pass. A 65,000-character body of `a.a.a.` and one of backticks finish fast.
- HTML, Markdown, shell and `${{ }}` text comes out unchanged as plain strings; a forged `### Console` in the line stays in the line.
- One broken issue among good ones is counted and the others stay. No issues: three empty lists. No `account`, `seq` or login anywhere in the output. 51 answers: 50 listed, 51 counted.
- `npm run lights` and its tests still pass.

### The command (st_25b51727)

- The sample file gives three files showing all four lights and at least one of each dropped reason; one documented command.
- Against a fake server on `127.0.0.1`: two or more pages; 500 and 403 on page two write nothing and exit non-zero; a `next` on another origin is not followed; 410 and `[]` give empty lists; the token appears in no output.
- The same input gives byte-identical files.

### Job and publishing (st_6f2295ac)

- `deploy.yml` follows contracts 3 and 6; `kept-build.mjs` tested against the fake server: newest wins, expired, another branch and another repository are refused, none found, two pages.
- On made-up folders: a `build/web` from "download" plus the list command keeps every app file and replaces an old `list/`; a missing `index.html` fails.
- The built service worker holds the denylist and no `list/` entry in its precache; `npm run build` passes.
- A test fails if a workflow mentions `github.event.issue`, `github.event.label`, `github.event.comment` or `github.event.sender`, or uses an action in `deploy.yml` without a 40-digit SHA.
- Say that only a push can prove: the YAML being accepted (no YAML parser is at hand without a new dependency), the `if` conditions, permissions, the artifact lookup and download, the environment accepting an `issues` run, and the body of a real entry.

### Documentation (st_b46a6822)

- As the card's item says, plus: the labels `not listed` and `game report` to create; "removed" in `legal.md` and the form means left out of the list, not deleted from GitHub; `legal.md` says the list repeats console, name, number, fingerprint, version, answer, line and time, and no account name; `docs/game-list.md` "For the list job (not built)" brought up to date.

### Review (st_f66e46a7)

- As the card's item says, plus: walk the table in contract 7 against the YAML; add to the human check: create the two labels, look at the first real entry's text, open `list/gba.json` in a browser that has Pipit installed.

## Uncertainties

- **No real entry has been seen** (finding 6). The first one settles the body's shape; if it differs, only `issue.ts` changes.
- That the repository is public is inferred from the licence and Pages; `required` form fields and free runners both depend on it. Artifact storage is not stated as free for public repositories on the billing page read.
- That a Pages deploy replaces the whole site is how artifact deploys work, but no page read says it.
- From memory, not read: Pages caches files for about 10 minutes, so "soon" may be that long; Pages allows other origins to read them (F-365 needs this for the desktop app); a job-level `if` behaves as written in contract 6.
- The list endpoint may lag a moment behind the event that triggered the run; running the workflow by hand mends that.
- The API ceiling: each publish reads one request per 100 issues and pull requests, so at 5,000 of them about 20 publishes an hour fit. Past that, filter or store.

## Recommendations

1. Build the three slices in order, as above.
2. Tell F-362's design that any new form field goes before "In your own words" (finding 3).
3. Louis, after the push: create the labels `game report` and `not listed`.
