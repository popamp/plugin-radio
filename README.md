# Internet radio for Popamp

A [Popamp](https://github.com/popamp/popamp) catalog plug-in: the
internet radio stations of [radio-browser.info](https://www.radio-browser.info),
a free directory kept by its listeners, as an entry of the library's
tree, **Internet radio**.

It holds four folders: **Most voted**, and **Genres**, **Countries** and
**Languages**, each a folder of its stations. A folder holds its most
voted stations, 500 at first; set how many on the plug-in's page in
Preferences (50 to 5000). The player reads a folder whole when you open
it, so that number is what each folder costs on a metered connection.
Genres are the tags of at least 100 stations and languages those of at
least 20: the rest are mostly a town, a frequency or a typo.

Stations show like your own tracks: their name, genre, country, bitrate
and format in the columns, which you may change; they go into playlists,
take ratings and count plays. A spinner turns beside a folder while it
opens. When a station plays, the plug-in asks radio-browser.info for its
stream (which counts the listen, as the directory asks of programs),
and Popamp plays it like any stream. Stations that only give HLS
(`.m3u8`) are left out: Popamp does not play HLS. With no network a
station is skipped, like a file on a disk that is not there.

It may connect only to `all.api.radio-browser.info`; the streams
themselves are opened by Popamp. It runs no programs and reads no files.

## Install

You need Popamp 1.6.0 or newer with plug-ins (Popamp Plus). Clone it into
Popamp's plug-ins folder:

```sh
git clone https://github.com/popamp/plugin-radio ~/.local/share/popamp/plugins/radio
```

The folder must be called `radio`, the plug-in's id. Then in Popamp:
Options > Plug-ins…, tick Internet radio, allow its address and press
OK. To update: `git pull` in that folder.

## Build

```sh
rustup target add wasm32-unknown-unknown   # once
./build.sh                                 # writes plugin.wasm
cargo test                                 # the folders and the answers
```

`src/browser.rs` says what to ask radio-browser.info for each folder and
what its answers hold; it is plain Rust, tested natively. `src/plugin.rs`
is the plug-in's calls, `browse` and `open`, described in
[popamp-plugin-api](https://github.com/popamp/popamp-plugin-api), and
only sends the requests.

## License

MIT or Apache-2.0, at your choice. The directory is run by others, and
the plug-in only asks it.
