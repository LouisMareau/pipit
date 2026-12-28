// Reading from GitHub's API for the scripts that .github/workflows/deploy.yml
// runs. The repository, the API's address and the token come from
// GITHUB_REPOSITORY, GITHUB_API_URL and GITHUB_TOKEN.
//
// What GitHub sends holds strangers' text, so messages here hold only numbers
// and words of our own, never an error's message, which may quote what it
// could not read. The reasons are in docs/research/game-list-job.md.

const PAGE_TIMEOUT_MS = 30_000;

/** A failure whose message is safe to print. */
export class Failure extends Error {}

/** Runs a script's work; a failure is printed and makes the script, and so its job, fail. */
export async function main(work) {
  try {
    await work();
  } catch (error) {
    console.error(error instanceof Failure ? error.message : `Unexpected ${codeOf(error)}.`);
    // Not process.exit(): on Windows, Node can crash when it is cut off while a connection closes.
    process.exitCode = 1;
  }
}

/** What kind of error it is, such as ENOENT, without its message. */
export function codeOf(error) {
  return error?.cause?.code ?? error?.code ?? error?.name ?? "error";
}

/** The JSON value in `text`; undefined when it is not JSON. */
export function parseJson(text) {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

/**
 * Everything on all pages of `path` (after `/repos/<owner>/<name>/`), or a
 * failure: never a part. `listIn` gives the list in a page's JSON value. Null
 * when GitHub says the feature is switched off (410).
 */
export async function readPages(path, listIn) {
  const { GITHUB_REPOSITORY: repository, GITHUB_TOKEN: token, GITHUB_API_URL: base = "https://api.github.com" } = process.env;
  if (!/^[\w.-]+\/[\w.-]+$/.test(repository ?? "")) throw new Failure("GITHUB_REPOSITORY must hold owner/name.");
  if (!token) throw new Failure("GITHUB_TOKEN is not set.");
  if (!URL.canParse(base)) throw new Failure("GITHUB_API_URL is not an address.");

  const { origin } = new URL(base);
  const items = [];
  const seen = new Set();
  let url = `${base}/repos/${repository}/${path}`;
  while (url) {
    seen.add(url);
    const page = seen.size;
    const { status, link, text } = await fetchPage(url, token, page);
    if (status === 410 && page === 1) return null;
    if (status !== 200) throw new Failure(`GitHub answered ${status} on page ${page}.`);
    const list = listIn(parseJson(text));
    if (!Array.isArray(list)) throw new Failure(`Page ${page} from GitHub does not hold the list it should.`);
    for (const item of list) items.push(item);

    url = nextPage(link, url);
    // The token goes with every request, so only to the server it is for.
    if (url && new URL(url).origin !== origin) throw new Failure(`Page ${page} leads to another server.`);
    if (seen.has(url)) throw new Failure(`Page ${page} leads back to an earlier one.`);
  }
  return items;
}

async function fetchPage(url, token, page) {
  try {
    const response = await fetch(url, {
      headers: {
        accept: "application/vnd.github+json",
        authorization: `Bearer ${token}`,
        "user-agent": "game-list-job",
        "x-github-api-version": "2022-11-28",
      },
      // A redirect is then a status other than 200, and so a failure.
      redirect: "manual",
      signal: AbortSignal.timeout(PAGE_TIMEOUT_MS),
    });
    return { status: response.status, link: response.headers.get("link") ?? "", text: await response.text() };
  } catch (error) {
    throw new Failure(`Cannot read page ${page} from GitHub (${codeOf(error)}).`);
  }
}

/** The address marked `rel="next"` in a `link` header; null on the last page. */
function nextPage(link, from) {
  const next = /<([^>]*)>;\s*rel="next"/.exec(link)?.[1];
  if (next === undefined) return null;
  if (!URL.canParse(next, from)) throw new Failure("GitHub's address of the next page cannot be read.");
  return new URL(next, from).href;
}
