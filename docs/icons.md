# Icon packs

An icon pack is one archive, imported and replaced as a whole. It cannot be
edited icon by icon: either every drawing it names comes into force, or the
previous pack (or the built-in set) stays. The built-in drawings are compiled
into the binary, so a missing, old or corrupt pack never leaves a blank
toolbar.

## The archive

```text
icons.zip
├── manifest.json
└── icons/
    ├── fit.svg
    ├── run.svg
    └── …
```

- `manifest.json` sits at the root and is the only member the loader looks for
  by name.
- One `icons/<key>.svg` per icon, keyed by the name the code uses: `fit`,
  `run`, and the rest of the keys listed in Preferences.
- A `.zip` may use deflate or stored members; no other container is read.

### manifest.json

```json
{
  "name": "Shop Pack",
  "version": 1,
  "keys": ["fit", "run"]
}
```

| Field | Meaning |
| --- | --- |
| `name` | The pack's name, shown in Preferences. Must not be empty. |
| `version` | The pack format version. This build reads `1` and refuses any other. |
| `keys` | The icon keys the pack carries. |

Unknown fields are ignored, so a newer writer may add fields without breaking
this build.

`keys` may be absent. Then the loader uses every `icons/<key>.svg` member that
is present. A member the manifest does not name is ignored: a pack may carry a
preview, a README or drawings for a newer build without effect.

## What the loader does

- The archive is read through the project archive guard: an entry that is
  absolute, contains `..`, a root, a drive letter, a colon, a NUL or an empty
  component is refused with the entry named, as is a symlink. The same caps
  apply: 4 096 entries, 256 MiB per entry, 1 GiB in total and a 200:1
  decompression ratio. See [security-queue.md](security-queue.md).
- Every drawing the manifest names is parsed with `resvg` and rasterised once
  to a 128 × 128 square, scaled to fit and centred. The textures are kept for
  the life of the read, so a frame costs no parsing.
- A key the build does not have is ignored and keeps its built-in drawing.
- A drawing that cannot be parsed, is over 256 KiB, or has no `icons/<key>.svg`
  member is reported against its key, and that key keeps the built-in drawing.
- Import refuses the whole archive when any key it names cannot be drawn, and
  names the key. The installed pack is not touched until the source has been
  read successfully.
- A key that is not in the pack falls back to the built-in icon.

## Where it lives

The pack is `icons.zip` beside the layout, in the platform config directory
(`$XDG_CONFIG_HOME/etcharion/icons.zip`, or `~/.config/etcharion/icons.zip`; on
Windows, `%APPDATA%\etcharion\icons.zip`).
It is read at startup.

Preferences → Look → Icons shows the pack's name and version, the number of
icons it replaces, and the reason for any refused key. **Import** reads the path typed
there, validates every drawing, copies the archive beside the installed one and
renames it into place, so the replacement is atomic. **Remove** deletes the
archive.

Replacing or removing a pack takes effect in the same frame: the rasterised
icons and their textures are rebuilt, so no restart is needed. A pack that
fails to load at startup leaves the built-ins in force and shows its error in
the same section.

## Drawing rules

A drawing is an SVG on a 24 × 24 canvas with a white stroke, as the built-in
files are; the interface tints it with the theme, so one file serves the dark,
midnight and light palettes. Any canvas size is accepted and fitted to the
square. The keys and the built-in artwork are not changed by a pack: a pack
only replaces the drawings of keys that already exist.
