# Biome probe

Runs the engine's `/locate biome` search (the one the compass's API call reaches) on a prepared
resource snapshot, with the compass's passes, for the biomes named. Build it as a crate depending on
`horizon-world` from the Horizon checkout the native mod is pinned to (plus `serde_json`), then:

    PACKS=<bop>:<gensokyo> biome-probe <snapshot> <seed> horizon_gensokyo_legacy:misty_lake ...

`<snapshot>` is a folder in `.horizon-cache/mod-content`; each `PACKS` folder holds a mod's `data/`
(Biomes O' Plenty's from its `.hmod`, Gensokyo Legacy's `content/`). `--natural` in place of biome ids
counts biomes over a 65,536-block grid instead. `EXTRA=16384/256,...` adds passes. Gensokyo's biome
feature lists need its native feature ordering, so clear them in the probe's copy.
