# Pipit

A clean, free Game Boy Advance and Game Boy Color emulator for the browser, your phone and the desktop.

## Features

- **Accurate:** tested against open test ROMs. Original games and ROM hacks both work.
- **Runs anywhere:** keyboard, touch or controller, and offline once installed.
- **Private:** your games and saves stay on your device unless you send them or play together.
- **Send to another device:** pair with a code and send a game with its save directly.
- **Nintendo DS:** in progress, and already plays games in the browser.
- **PlayStation:** early. [Small programs run](docs/getting-started.md#playstation-add-a-program-and-watch-it-draw), turning 3D models included, with a controller and a memory card, on Pipit's own BIOS. Games on disc do not run.
- **Does this game work?** answer for a game and, if you choose, [send your answer](docs/legal.md#what-an-entry-holds) to Pipit's public GitHub page.
- **Which games work?** read what players answered, without an account: follow the link in the library, or open [`games/`](docs/game-list.md#the-list-page) on the website.
- **Lights on your games:** a game with answers shows on its card [whether it works](docs/game-list.md#lights-in-the-library). Pipit downloads the public lists and matches them on your device.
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
