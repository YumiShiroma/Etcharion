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
silent replacement. Import merges by id (replace) and is a single undo step.
The library is stored in the project archive, so an imported library survives a
save.

The interface has a search field in the aperture and component panels; it
matches names and tags.

## What is not built yet

The editors beyond apertures and footprints: stencil recipes and symbols can be
authored through the operations, but there is no dialog for them yet, and a part
is still a list of pads rather than a footprint with pins, pads and a symbol
reference. A full Library Manager window is still the next step; the search
field, import/export and persistence are in place.

## Testing

Round trip through JSON, id replacement, search, aperture apply, missing item,
and footprint placement are covered by unit tests.
