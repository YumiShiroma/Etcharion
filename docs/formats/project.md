# Project format (`.etcharion`)

A project archive is a ZIP file containing a JSON manifest plus the regenerated
Gerber and Excellon members. The canonical model is authoritative: reopening a
project does not depend on the original source files.

## Decision for 0.0.x

**Read v6, write v6.**

- v6 is the version the Python oracle produces and consumes.
- Compatibility is proven by the oracle opening a Rust-written archive, not by
  our own tests agreeing with themselves.
- v7 is only considered at 0.1.0, and only if a field genuinely cannot be
  expressed in v6.

Changing the format requires an ADR. There is no user base yet that would
justify the risk.

## Contents

| Member | Contents |
|---|---|
| `manifest.json` | format version, board metadata, layers, drills, apertures, nets, components, stackup, materials, libraries, test points |
| `gerber/*.gbr` | regenerated artwork |
| `excellon/*.drl` | regenerated drill and mill data |

Colours and stacking order live in the manifest because they are user data, not
geometry, and must survive a save.

## Migration

Every older version migrates on load. A migration is a pure function from the
old manifest to the new one, covered by a fixture per version. There is no
"best effort" parse: a broken archive is an error with a member name and a
reason.

## Testing

- Round trip: read → write → read produces the same canonical board.
- Oracle round trip: Python opens the Rust archive, Rust opens the Python
  archive.
- A fixture per historical version.
