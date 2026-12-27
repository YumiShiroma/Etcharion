# Updates

Etcharion keeps all network access out of the application binary. Update
checking is an optional, separate helper that runs once per day at most, leaves
a small local cache, and lets the interface show a quiet badge.

## Pieces

| Piece | Where | What it does |
| --- | --- | --- |
| `etcharion-update` | `crates/update` | Version comparison, cache format, fixed GitHub releases URL, and the `curl` request |
| `etcharion-update-check` | binary from the same crate | One request, atomic cache write, exit; spawned detached by the interface |
| Interface cache state | `crates/ui/src/update.rs` | Reads the cache, shows the opt-in card and the top-bar `Update <version>` badge |
| Preference | Layout `check_updates`, `seen_update` | Off by default; remembers the version whose badge was opened |

The interface has no HTTP or TLS code and does not depend on `curl`. The helper
carries no TLS stack either: it invokes the system `curl` with a fixed URL, a
fixed User-Agent, an 8-second total timeout, a 4-second connect timeout, an
HTTPS-only protocol restriction and a 256 KiB response cap. If `curl` or the
helper is missing, the check fails silently and the rest of the program is
unaffected.

## Flow

1. The user turns on **Preferences → Files → Software updates → Check for
   updates at startup**. The default is off, so a fresh install never contacts
   the network for updates.
2. At startup the interface reads the cache. If it holds a release newer than
   this build that the user has not opened yet, the top bar shows
   `Update <version>`.
3. If checks are enabled and the cache is missing or older than 24 hours, the
   interface spawns the sibling `etcharion-update-check` process without waiting
   for it. One attempt is made per launch; the helper's completion wakes the
   window for a repaint and its result may be shown in the same session.
4. The helper requests
   `https://api.github.com/repos/YumiShiroma/Etcharion/releases?per_page=20`,
   picks the newest non-draft release with a valid version, and atomically
   writes `update.json`.
5. Clicking the top-bar badge opens the release page in the system browser and
   records that version in `seen_update`, so the badge stays quiet for it.

Nothing is downloaded, extracted or executed. There is no auto-updater, no
background service and no retry loop.

## Cache

The cache path is:

- Linux/Unix: `$XDG_CACHE_HOME/etcharion/update.json`, or
  `~/.cache/etcharion/update.json`;
- Windows: `%LOCALAPPDATA%\etcharion\update.json`.

`ETCHARION_UPDATE_CACHE` overrides the path for a portable build or a test.
The file is plain JSON:

```json
{
  "checked_at": 1798320000,
  "latest_version": "0.1.2-0101",
  "release_url": "https://github.com/YumiShiroma/Etcharion/releases/tag/v0.1.2-0101"
}
```

The version must parse as the `major.minor.patch[-suffix]` scheme used by the
releases; a leading `v` is accepted on tags and stripped. The release URL must
start with `https://github.com/YumiShiroma/Etcharion/releases/`; otherwise the
interface falls back to the fixed latest-release page. Files larger than 4 KiB,
malformed JSON and invalid fields are ignored. Writes go to a temporary file and
are renamed into place.

## Privacy

- **Opt-in.** `check_updates` is false in `Layout::default` and in every old
  layout that lacks the key.
- **No identifiers.** The request carries no install ID, machine ID, user name,
  current version, usage counter, project name or path. The only headers are a
  constant `User-Agent` and the GitHub API accept/version headers.
- **One endpoint.** The URL is a compile-time constant; a response cannot point
  the helper at another host, and a foreign `html_url` in the response is
  ignored.
- **Bounded and quiet.** One request per 24 hours, short timeout, response cap,
  no retries in the background and no error noise in the interface. The only
  party that sees the request is GitHub (IP address and time, as with any HTTPS
  request), and this page plus the in-app Help text say so.
- **Local only.** The cache holds only the timestamp, version and validated
  release URL; it is not sent anywhere.
- **Manual path remains.** About → `Check for updates` opens the GitHub release
  page in the browser without involving the helper.

## Build and installation

The helper is an ordinary workspace crate and builds separately:

```bash
cargo build --release -p etcharion-update
```

Its binary is `target/release/etcharion-update-check` (with the platform
executable suffix on Windows). The Linux, macOS and Windows packages ship it
beside the main executable; for a manual build install it in the same directory
as the main executable (`etcharion` or `etcharion-dev`). The interface looks for
the sibling file `<exe dir>/etcharion-update-check` and skips the check if it is
absent. The helper accepts `--cache <path>` and `--version`; other arguments
exit with code 2.
