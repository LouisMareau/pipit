// A made-up GitHub API on this computer, and a way to run the scripts that
// read it (scripts/*.mjs) as a job does. The real GitHub is never called.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { fileURLToPath } from "node:url";

export const TOKEN = "made-up-token-1234";

/** Runs a script from `web/`, as npm does. Not spawnSync: the fake server lives in this process. */
export function runScript(script, args, env = {}) {
  const cwd = fileURLToPath(new URL("..", import.meta.url));
  // The computer's own GitHub settings, as in CI, must not leak in.
  const none = { GITHUB_REPOSITORY: undefined, GITHUB_TOKEN: undefined, GITHUB_API_URL: undefined, GITHUB_OUTPUT: undefined };
  const child = spawn(process.execPath, ["--import", "./tests/resolve-ts.mjs", `scripts/${script}`, ...args], {
    cwd,
    env: { ...process.env, ...none, ...env },
  });
  let output = "";
  for (const stream of [child.stdout, child.stderr]) stream.setEncoding("utf8").on("data", (text) => (output += text));
  return new Promise((resolve, reject) => {
    child.on("error", reject);
    child.on("close", (status) => resolve({ status, output }));
  });
}

/**
 * Runs a script against a fake GitHub. `answer(page, origin)` gives each
 * page's `{ status, body, next, location }`; a `body` that is not text is sent as JSON.
 */
export async function runOnGithub(script, args, answer, env = {}) {
  const requests = [];
  let origin;
  const server = createServer((request, response) => {
    const url = new URL(request.url, origin);
    requests.push({ method: request.method, url, headers: request.headers });
    const { status = 200, body = [], next, location } = answer(Number(url.searchParams.get("page") ?? 1), origin);
    const headers = { "content-type": "application/json" };
    if (next) headers.link = `<${origin}/>; rel="first", <${next}>; rel="next", <${origin}/>; rel="last"`;
    if (location) headers.location = location;
    response.writeHead(status, headers).end(typeof body === "string" ? body : JSON.stringify(body));
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  origin = `http://127.0.0.1:${server.address().port}`;
  try {
    const result = await runScript(script, args, { GITHUB_REPOSITORY: "made-up/repo", GITHUB_TOKEN: TOKEN, GITHUB_API_URL: origin, ...env });
    assert.ok(!result.output.includes(TOKEN));
    return { ...result, requests };
  } finally {
    server.closeAllConnections();
    await new Promise((resolve) => server.close(resolve));
  }
}

export const pageUrl = (origin, page) => `${origin}/repositories/1/anything?per_page=100&page=${page}`;
