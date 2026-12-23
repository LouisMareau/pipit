# The Other tab

The startup page has an **Other** tab for programs that are not consoles. In the desktop app it
is a saved list: add a program from the folder where you installed it, then start it, see
whether it is running, stop it, or remove it from the list. A second button adds the fan game
Pokémon Infinite Fusion 2: you pick its folder and Pipit finds the game's program itself, and
that game plays inside Pipit's own game screen, with Pipit's keyboard, controller, touch and
volume (in the game's settings button on the top bar, as for console games),
instead of in a window of its own.
Each game is in the list once; that button hides while the game is listed. When Infinite Fusion 2
has more than one save file, its card unfolds a list so you choose the save to start on. Pipit
backs up all saves first, sets the others aside while the game runs and puts them back when it
closes (or at the next start after a crash); it never edits a save. In a desktop app built
from a source checkout, a **Rebuild and play** button next to Launch builds Pipit again, restarts
it into the new build and starts the game there ([how it works](../desktop/README.md#rebuild-and-play)).

It works only in the desktop app. In a browser or on a phone the tab says that starting other
programs needs the desktop app, and nothing more. Pipit starts only what you installed
yourself. It bundles none of these programs and downloads none, and removing an entry never
touches their files. See [desktop/README.md](../desktop/README.md#the-launch-bridge) for how it
works and [legal.md](legal.md) for the line it stays inside.
