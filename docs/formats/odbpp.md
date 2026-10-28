# ODB++

## Read

- Job directories and ZIP or `.tgz` archives.
- `matrix/matrix` for layer order and type; the matrix is authoritative, never
  the file names.
- `features` for pads, traces, surfaces and their attributes.
- `netlists/cadnet/netlist` for nets and component connectivity.
- Component files for placement, rotation, side and properties.
- `attrlist` for stackup properties: thickness, material, copper weight.

## Write

- Directory, ZIP and `.tgz` output.
- Matrix layers, features, drills, nets, components and stackup attrlists.
- The same geometry subset the reader accepts, so a round trip is exact.

## Must round-trip

Layer order and type, nets, component placement and pins, stackup rows, and
drill layers.

## Testing

- Parity corpus: model comparison and archive comparison against the oracle.
- Round-trip: read → write → read produces the same canonical board.
