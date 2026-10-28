# Connectivity extraction

Copper becomes nets by geometric contact, not by trusting the imported net
names. That is the point: the imported names are what a fabricator wants
checked, so the extractor rebuilds connectivity from the artwork and lets a
comparison say whether the two agree.

## Rules

1. Two copper objects on the same layer join when their outlines touch or when
   one lies inside the other.
2. A drill joins every copper object it lands in, across layers. That is how a
   via connects the top and bottom of a board without any metadata.
3. Everything else stays apart.

The first rule runs through an R-tree over object boxes, so only nearby pairs
are compared. The second runs through an index of copper boxes, because a scan
over every object per hole is quadratic.

## The midpoint shortcut

A trace that ends inside a pour is the common case, and it costs one
point-in-polygon test rather than a segment sweep. Without it the sample board
took 137 seconds; with it, the same board extracts in a fraction of that and
finds more connections, because a trace fully inside a pour has no boundary
contact at all and the sweep alone would have missed it.

## Limits

- Regions participate, which is why extraction on a board with large pours is
  the slowest case. A segment index per layer would fix it; the pairwise sweep
  is exact but does not scale to pours with thousands of vertices.
- Curved copper is compared as its sampled polyline, which is what the model
  stores.
- Nets are not compared against IPC-D-356 yet, and DFM does not use them, so
  same-net copper is still reported as a clearance violation. Both are recorded
  as open work.
