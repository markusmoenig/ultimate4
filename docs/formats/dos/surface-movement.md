# DOS surface movement

Surface movement combines the party's transport with properties of the current and
destination tiles. Ultimate4 stores these properties in the DOS adapter and passes a
release-neutral movement table to the core engine.

## Implemented rules

- On foot, movement requires permission to leave the current tile in the movement
  direction and permission to enter the destination in that direction.
- On horseback, the walking checks also apply and the destination must allow creatures.
- A ship may enter only a sailable destination. DOS sea and deep-water tiles (`0` and
  `1`) are sailable; shallows (`2`) are not.
- Direct movement input while in a balloon does not change position. Balloon drift is a
  wind/turn-system operation and has not yet been implemented.
- Both axes of the surface map wrap.

The DOS table marks water, mountains, structures, people, signs, walls, energy fields,
and creature shapes as unavailable to walking. The Lord British's Castle entrance tile
(`14`) retains its directional walk-on and walk-off restrictions instead of being reduced
to a simple passable/blocked value.

## Deliberately deferred

This layer decides whether an attempted step may change the party coordinate. It does not
yet implement ship turning, wind, balloon drift, terrain movement delays, field or swamp
effects, encounters, or turn advancement. Those behaviors need a game clock and command
state rather than additional collision flags.

## Verification

Tests build small maps and generated party records; no original game assets are stored in
the repository. They cover blocked walking, directional map wrapping, ship-only water,
foot-only land, balloon input, and decoding each known transport class.

## References

- [xu4 source repository](https://sourceforge.net/p/xu4/engine/ci/master/tree/)
- [Ultima IV internal formats](https://wiki.ultimacodex.com/wiki/Ultima_IV_internal_formats)
