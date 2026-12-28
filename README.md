# Pipit

A clean, free Game Boy Advance and Game Boy Color emulator for the browser, your phone and the desktop.

## Features

- **Accurate:** tested against open test ROMs. Original games and ROM hacks both work.
- **Runs anywhere:** keyboard, touch or controller, and offline once installed.
- **Private:** your games and saves stay on your device unless you send them or play together.
- **Send to another device:** pair with a code and send a game with its save directly.
- **Nintendo DS:** in progress, and already plays games in the browser.
- **PlayStation:** just started. It runs [processor test programs](tests/README.md#playstation) from the command line, not games.
- **Does this game work?** answer for a game and, if you choose, [send your answer](docs/legal.md#what-an-entry-holds) to Pipit's public GitHub page.
- **Other games:** the desktop app can also start programs you installed yourself.

No games or BIOS files are included.

## Run it

You need Rust and Node.js 20 or newer.

```bash
cd web
npm install
npm run dev
```

## Learn more

- [Building and testing](docs/getting-started.md)
- [The Other tab](docs/other-tab.md)
- [Architecture](docs/architecture.md)
- [Roadmap](docs/roadmap.md)
- [Contributing](CONTRIBUTING.md)

MIT license. Pipit is not affiliated with or endorsed by Nintendo or Sony. See the [legal notes](docs/legal.md).
