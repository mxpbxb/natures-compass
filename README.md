# Nature's Compass

A compass that finds biomes, for [Horizon](https://playhorizon.dev). A port of
[Nature's Compass](https://github.com/MattCzyr/NaturesCompass) by ChaosTheDude.

## How it plays

- **Craft** it from a compass, four logs and four saplings (any kind):

  ```
  S L S
  L C L
  S L S
  ```

- **Right-click** it for the biome screen: every biome, modded ones included, in a scrolling list with
  the mod each comes from. Type to filter by name or mod, and sort by name or by mod. Double-click a
  biome, or select it and press Search (or Enter), to search for the nearest of it in the dimension you
  are in (a Nether biome is found from the Nether).
- When it is found, the needle **points to it**, and the action bar shows its coordinates and how far
  away it is. While nothing is found, the needle spins.
- Search again whenever you like; the compass remembers the last biome it found.

## Modded biomes

The list is every biome the world registers, so a biome mod's biomes appear without anything here
knowing about it: Gensokyo Legacy's 17 (Misty Lake, the Forest of Magic, the Bamboo Forest of the
Lost, Youkai Mountain and the rest), Biomes O' Plenty's, and any other's. Each is named as the game's
language names it (`biome.<mod>.<biome>`), shown with its mod, and found by the game's own generator
search, as `/locate biome` finds it, a little each tick so the server never stops for it, out to 65,536 blocks (the rarest Gensokyo
biomes can be that far).

## Two parts

Install both from the launcher's Mods page, then press Build:

- **Nature's Compass** (`naturescompass_native`, the `.hnmod`): the code. It is a native mod: it runs with
  your account's permissions, so the launcher asks before building it.
- **Nature's Compass (assets)** (`naturescompass`, the `.hmod`): the item, its art, names and recipe.

## Not ported

The original's info screen, teleporting and per-biome settings. The search uses the game's
own biome locator.

## Building

`python3 tools/gen_naturescompass.py NaturesCompass-1.18.2-1.9.7-forge.jar content` writes the content mod
from the original jar (its textures and item names). `cargo horizon-mod build` in `content/` makes the
`.hmod`. `native-sdk/` is the native mod (an SDK package): copy the pinned Horizon SDK into
`native-sdk/.horizon` and run `cargo horizon-mod build` there for the `.hmod`; `cargo test --lib` runs its
tests, which check every biome Gensokyo Legacy places is listed and named (`tests/` holds its placement
and names). `native/` is the old source, for Horizon before SDK native mods.

## Credits and licence

- Nature's Compass is by ChaosTheDude (Matt Czyr), licensed
  [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/). The compass textures and item
  names in `content/` are from it, unchanged.
- This port, code included, is by mxpbxb and is shared under the same licence: CC BY-NC-SA 4.0. See `LICENSE`.
- No Minecraft code or assets are included.
