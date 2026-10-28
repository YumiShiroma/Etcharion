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

`etcharion library <board> --collect` runs the collector: the Arduino Mega yields
18 aperture items across its layers.

## What is not built yet

The editors. Apertures can be collected and applied, footprints exist as pads,
but there is no dialog to author a stencil recipe, a symbol or a part with pins,
and no Library Manager window. Those are interface work on top of a model that
already round-trips.

## Testing

Round trip through JSON, id replacement, search, aperture apply, missing item,
and footprint placement are covered by unit tests.
