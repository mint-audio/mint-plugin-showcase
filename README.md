# Song Garden, the showcase plugin for Mint

Every song you finish becomes a plant in your garden. Play it again and it grows; like it and it gets a golden rim. A flower has the colour of the song's cover and a shape that comes from the song, so two people with the same song grow the same flower. On Sunday the week's best flowers become a bouquet that you can save as a playlist.

It is a toy, and it is there to show **everything a plugin of Mint can do**: a plugin can be a whole feature, with its own pages, programs and data, on the web, on phones and on Windows, in every one of Mint's themes.

It needs no internet, no account and no key.

## Try it

```sh
MINT=mint ./build.sh --here                  # builds, signs, fills source/
mint source add ~/mint-plugin-showcase/source
mint plugins install showcase
```

Mint says what the plugin wants before it is installed. Then finish a song, or choose **Plant in my garden** in a song's menu. As an administrator, open **Look after the gardens**: the list *What this plugin shows* ticks itself when something has really worked, and says what there is still to try. So it is also a test of Mint.

To see every stage in a few minutes, set **How fast plants grow** to *Fast* in the plugin's settings.

## What it shows

| A plugin can | Here |
| --- | --- |
| bring music | *Garden Sounds*, four recordings with covers, quality, licence and timed words. [`catalog.rs`](src/catalog.rs) |
| have pages, some of them only for administrators | Garden, Plant, Flower book, Neighbours, Bouquet, Look after the gardens. [`pages.rs`](src/pages.rs) |
| use every block and every field | spread over the pages; *Garden hours* has all seven fields |
| put a card on Home, and a tab into now playing with a bar that moves with the song | `home` and `panel` in [`pages.rs`](src/pages.rs) |
| add entries to the menus of songs and albums | *Plant in my garden*, *Plant songs from this album*. [`acts.rs`](src/acts.rs) |
| have settings for members and for the server, also secret ones | [`plugin.json`](plugin.json); they arrive with every question |
| hear what happens | plays, likes, changed settings, members who leave. [`events.rs`](src/events.rs) |
| work at set times | the weather, the night's rest, the bouquets |
| change open screens and send messages | `News` in [`mint.rs`](src/mint.rs) |
| play, queue, offer a playlist, copy, link, open pages, ask first | all over the pages |
| know members' names, if it says so | Neighbours, only of those who share their garden |
| have a second program | the painter, which makes all pictures and sounds. [`painter/`](src/painter) and `Helper` in [`mint.rs`](src/mint.rs) |
| keep its own data, which Mint backs up | a file for each member. [`store.rs`](src/store.rs) |
| tell administrators what is wrong | `Troubles`; send the painter away and look at the Health page |

Left out on purpose:

- **`music`, `download` and `video`.** Mint uses only the first plugin that does each, so a toy could take over the server's search and downloads.
- **Windows and macOS programs.** Mint's servers run on Linux, and a plugin with data of its own never runs on volunteers' computers. Its pages work in every app.
- **Signing in to an account** in the terminal. Other plugins show it.
- **`files`**, which this version of Mint doesn't have yet.

## The rules of the garden

| Waterings until it is | Slowly | Usual | Fast |
| --- | --- | --- | --- |
| a sprout | 2 | 1 | 1 |
| a bud | 5 | 3 | 2 |
| a flower | 9 | 5 | 3 |
| in full bloom | 18 | 10 | 6 |

- A play to the end (or four minutes) is one watering. So are the **Water** button (once a day for each plant), a neighbour's help (once a day for each neighbour) and rain. Administrators choose how many a plant takes in a day.
- A like adds two waterings, once. One from before the song grew here waits for its plant.
- A plant left alone for 21 days sleeps; one play wakes it. Nothing dies, and nothing shrinks.
- The bed shows the 12 plants that were looked after last. The flower book has all, up to 1,000.

## Write your own

Copy [`src/mint.rs`](src/mint.rs). It knows nothing about gardens: it lets only Mint in, passes on its questions, holds the one for news open, and starts and watches a helper. Then answer the questions, as [`src/app.rs`](src/app.rs) does.

| File | |
| --- | --- |
| [`plugin.json`](plugin.json) | what people read before they install it, and what Mint allows it |
| [`src/garden.rs`](src/garden.rs) | the rules. No clock and no files, so they are easy to test |
| [`src/pages.rs`](src/pages.rs), [`src/acts.rs`](src/acts.rs), [`src/events.rs`](src/events.rs) | what is shown, what a tap does, what happens by itself |
| [`src/art.rs`](src/art.rs) | names a picture at once, and has it painted meanwhile |
| [`src/checks.rs`](src/checks.rs) | the list that ticks itself |
| [`tests/contract/`](tests/contract/mod.rs) | what Mint accepts, read strictly. Useful for your own plugin too |

Things worth copying:

- A member is only an id that means something to this plugin alone. Whatever belongs to somebody is looked up by it, never by something from the page.
- An event can come twice, so the ids of the last ones are kept in the same file as what they changed.
- A picture's name is a sum of what it shows, because Mint keeps pictures by their names.
- Every file is written next to the old one and renamed, so a backup never catches half of one.

## Build and test

```sh
cargo test                                  # starts the whole program on this computer; needs no internet
cargo run --example gallery pictures        # every picture the painter can make
./build.sh --programs                       # for both kinds of Linux servers: needs zig and cargo-zigbuild
./build.sh                                  # the same, then signs
```

The key of the source is `~/.config/mint/showcase-source.key`, or the file that `MINT_PLUGIN_KEY` names. The first build makes it. Signing needs a Mint that knows features, because older ones don't write down what a plugin asks for.

To run it without Mint, or with a garden that is already full:

```sh
mint-plugin-showcase demo /tmp/garden       # 60 plants for whoever comes first, and three neighbours
MINT_PLUGIN_PORT=8099 MINT_PLUGIN_TOKEN=secret MINT_PLUGIN_DATA=/tmp/garden MINT_PLUGIN_CACHE=/tmp/garden-cache mint-plugin-showcase serve &
curl -H 'Authorization: Bearer secret' -H 'x-mint-plugin-protocol: 2' http://127.0.0.1:8099/v2/feature/screen \
  -d '{"page": "garden", "who": {"id": "m_me", "name": "Ada", "settings": {}}, "server": {}}'
```

In builds for tests, `SHOWCASE_NOW` can name a file with the time in it, in milliseconds.

## Licence

[MIT](LICENSE). The sounds and pictures are worked out by the program and are [CC0](https://creativecommons.org/publicdomain/zero/1.0/): do with them what you like.
