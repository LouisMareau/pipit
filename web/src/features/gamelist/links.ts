// Whether text holds a link: entries that do are left out of the list. No DOM
// and no network. What counts, what is missed on purpose and why are in
// docs/research/game-list-job.md, contract 2.

/** Endings that make a link without a path after them. Others need one, or "great.It" would count. */
const ENDINGS = "com|net|org|io|gg|xyz|info|biz|app|dev|site|online|top|link|club|shop|page|cc|ly|ru|cn|tk";
const ENDING = `(?:${ENDINGS})(?![a-z0-9-])`;

// The text comes from strangers and may be 65,000 characters long. Each of
// these looks at a fixed amount of it around a dot or colon; a repeated group
// such as `(label\.)+` could take minutes.
const LINKS: readonly RegExp[] = [
  /:\/\//,
  /(?:mailto|magnet):\S/,
  /www\.[a-z0-9]/,
  // A host with a path.
  /[a-z0-9-]\.[a-z]{2,24}\//,
  // A bare domain.
  new RegExp(`[a-z0-9-]\\.${ENDING}`),
  // A numeric address with a path or a port.
  /\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}(?:\/|:\d)/,
];

const SPELLED_DOT = new RegExp(` dot (?=${ENDING})`, "g");

/** Give it the text before it is cut, or a link past the cut goes unseen. */
export function hasLink(text: string): boolean {
  const plain = undisguised(text);
  return LINKS.some((link) => link.test(plain));
}

/** A copy to search in, never to show: full-width letters, hidden characters and spelled-out dots made plain. */
function undisguised(text: string): string {
  return text
    .normalize("NFKC")
    .replace(/\p{Cf}/gu, "")
    .toLowerCase()
    .replace(/\u3002/g, ".")
    // Single spaces first, so the patterns below never scan a long run of them.
    .replace(/\s+/g, " ")
    .replace(/ ?[[({] ?(?:\.|dot) ?[\])}] ?/g, ".")
    .replace(SPELLED_DOT, ".");
}
