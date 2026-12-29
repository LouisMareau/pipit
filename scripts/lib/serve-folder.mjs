// A small file server without dependencies: gives the files of one folder to
// browsers and changes nothing. On its own it serves the home network, so that a
// phone can open a build of Pipit from this PC:
//
//   node serve-folder.mjs <folder> [port] [host]

import { createReadStream, realpathSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { networkInterfaces } from "node:os";
import { extname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const TYPES = {
  ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json",
  ".webmanifest": "application/manifest+json", ".svg": "image/svg+xml", ".png": "image/png", ".txt": "text/plain; charset=utf-8",
};

/** The file a request asks for, null if there is none inside `root`. */
function fileFor(root, url) {
  try {
    let file = resolve(join(root, decodeURIComponent(new URL(url, "http://x").pathname)));
    if (file === root) file = join(root, "index.html");
    // A link could still lead out of the folder.
    const real = realpathSync(file);
    return real.startsWith(root + sep) && statSync(real).isFile() ? real : null;
  } catch {
    return null;
  }
}

/** Serves `folder`; resolves to the server once it listens. Port 0 takes a free one. */
export function serve(folder, port, host) {
  const root = realpathSync(resolve(folder));
  const server = createServer((request, response) => {
    const file = request.method === "GET" || request.method === "HEAD" ? fileFor(root, request.url) : null;
    if (!file) {
      response.writeHead(404, { "content-type": "text/plain" }).end("Not found");
      return;
    }
    // Always the build that is there now.
    response.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream", "content-length": statSync(file).size, "cache-control": "no-store" });
    if (request.method === "HEAD") response.end();
    else createReadStream(file).on("error", () => response.destroy()).pipe(response);
  });
  return new Promise((done, failed) => server.once("error", failed).listen(port, host, () => done(server)));
}

/** This PC's addresses in the home network, without those of virtual machines and tunnels if others exist. */
function addresses() {
  const all = Object.entries(networkInterfaces()).flatMap(([name, list]) => list.filter((a) => a.family === "IPv4" && !a.internal && !a.address.startsWith("169.254.")).map((a) => ({ name, address: a.address })));
  const real = all.filter(({ name }) => !/vEthernet|WSL|Virtual|VMware|Docker|VPN|Tailscale|ZeroTier|Tunnel/i.test(name));
  return real.length ? real : all;
}

if (process.argv[1] && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))) {
  const [folder, port = "8080", host = "0.0.0.0"] = process.argv.slice(2);
  if (!folder) {
    console.error("usage: node serve-folder.mjs <folder> [port] [host]");
    process.exit(2);
  }
  try {
    await serve(folder, Number(port), host);
  } catch (error) {
    console.error(error.code === "EADDRINUSE" ? `Port ${port} is taken: is this already running in another window?` : error.message);
    process.exit(1);
  }
  console.log("\nOn a phone in the same Wi-Fi, open one of these addresses:\n");
  for (const { name, address } of addresses()) {
    console.log(`  Speed check:  http://${address}:${port}/bench.html   (${name})`);
  }
  console.log("\nKeep this window open meanwhile. Close it to stop.");
}
