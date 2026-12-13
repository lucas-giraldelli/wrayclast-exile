# Third-party material

## Exiled Exchange 2 data (MIT)

`data/en/stats.ndjson` and `data/en/items.ndjson` are copied unchanged from
[Exiled Exchange 2](https://github.com/Kvan7/Exiled-Exchange-2), which is itself a fork of
[Awakened PoE Trade](https://github.com/SnosMe/awakened-poe-trade). Both are MIT licensed.
The license text is in `data/LICENSE.exiled-exchange-2` and the upstream commit is recorded in
`data/SOURCE`.

The stat-matching and pseudo-stat logic in `cli/src/` is a Rust port of the approach used in
Exiled Exchange 2 (`renderer/src/parser/stat-translations.ts` and
`renderer/src/web/price-check/filters/pseudo/index.ts`).

## Fontin (not included)

The design prototype uses the Fontin and Fontin SmallCaps typefaces by exljbris. They are not
redistributed here; the prototype loads them from the system via `local()`.

## Path of Exile

Path of Exile 2 is a trademark of Grinding Gear Games. This project is not affiliated with or
endorsed by Grinding Gear Games.
