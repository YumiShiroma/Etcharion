# Libraries

A library item is a named, versioned payload. The payload is JSON so an item
written by one build is readable by another, and so a library file can be
inspected without this code. Payloads this build does not interpret are carried
and ignored, which keeps a vendor library alive through a round trip.

## Model

`Library` holds `LibraryItem`s: id, kind, name, version, tags and payload. Four
kinds are defined — aperture, part, stencil, symbol — plus `Other` for anything
else. Items are keyed by a stable id, so inserting the same id replaces rather
than duplicates.

`Board::library` carries the project library, and `search` matches names and
tags.

An aperture payload carries three keys: `shape`, the family's name for the
inspector's table; `parameters`, the flat list of numbers the first format used;
and `definition`, the whole shape. The definition is what is read back — the
flat list lost the corner style, the rotation of a rectangle, the points of an
outline and every macro — and the first two stay so a payload written by either
build can be read by the other.

## Operations

| Function | What it does |
|---|---|
| `collect_apertures` | stores every aperture a board uses as library items |
| `apply_aperture` | adds a stored aperture to a layer and returns its D-code |
| `add_footprint` | stores a footprint made of circular pads |
| `place_footprint` | puts a footprint's pads on a layer as flashes |

| `add_stencil` | stores a stencil recipe: thickness and expansion |
| `add_symbol` | stores a documentation symbol with numbered pins |
| `import_library` | merges a package into the board library as one undo step |
| `import_library_report` | the same, and says how many items were added and replaced |
| `delete_library_item` | removes one item, in one undo step |
| `aperture_shape_of` | reads an aperture item's shape back |
| `export_apertures_to` | writes the aperture items as JSON or ZIP by extension |
| `import_apertures_from` | reads them back and reports added / replaced |

`etcharion library <board> --collect` runs the collector: the Arduino Mega yields
18 aperture items across its layers; OpenAir-Max yields 333.

## Package file

```text
etcharion library export <board> [--collect] -o lib.json
etcharion library import <board> lib.json -o out.etcharion
```

The file is JSON with a marker and a version:

```json
{ "format": "etcharion-library", "version": 1, "items": [ … ] }
```

Reading rejects a foreign format, a version this build does not know, and a file
that lists the same id twice — an ambiguous vendor file is an error, not a
silent replacement. The bare list the aperture editor wrote before the marker
still reads, so an old file is not lost. Import merges by id (replace) and is a
single undo step. The library is stored in the project archive, so an imported
library survives a save.

A `.zip` path writes the same document as `apertures.json` inside an archive;
reading takes the first JSON member, so a library ZIP can be mailed as one file.

The interface has a search field in the aperture and component panels; it
matches names and tags. Aperture mode also has a **library manager**: every
aperture with its own outline drawn beside the name and size, a delete that is
one undo step, and import/export with the added/replaced report.

## Apertures out of a Gerber

`project::read_gerber_apertures` reads a file and returns every aperture that has
an outline, in D-code order. The editor's import window lists them with their own
outlines and can copy one two ways:

- **Add D-code** — a new definition with the shape exactly as the file had it,
  macros included. This is the only way to keep a multi-part macro, which has no
  single outline to edit.
- **Edit as outline** — for a shape that reduces to one ring; the ring goes to a
  new D-code and the editor opens on it.

Reading happens on the interface thread. A Gerber is small enough in practice,
but this is the same debt the first board load carries and it is recorded with it.

## What is not built yet

The editors beyond apertures and footprints: stencil recipes and symbols can be
authored through the operations, but there is no dialog for them yet, and a part
is still a list of pads rather than a footprint with pins, pads and a symbol
reference. The manager lists and edits apertures only; a part or a stencil item
is shown by its kind and not by a preview.

## Testing

Round trip through JSON, id replacement, search, aperture apply, missing item,
and footprint placement are covered by unit tests. So are the shape payload
(every family restores itself), the first payload format, the added/replaced
report, delete with undo, the ZIP round trip, and the refusals: a foreign marker,
an unknown version, a repeated id.
