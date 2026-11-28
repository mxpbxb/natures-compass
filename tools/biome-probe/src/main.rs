//! Nature's Compass probe: the engine's `/locate biome` search (the one the compass's API call
//! reaches), on a real resource snapshot, for every biome Gensokyo Legacy places in the Overworld,
//! with the compass's own passes.
use horizon_world::{
    level::data,
    worldgen::{
        generator::{BiomeSearch, GeneratorData, OverworldGenerator},
        overrides::WorldgenOverrides,
    },
};
use std::path::Path;

const PASSES: [(i32, i32); 3] = [(1024, 16), (4096, 64), (8192, 128)];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let root = Path::new(&a[1]);
    let seed: i64 = a.get(2).map(|s| s.parse().unwrap()).unwrap_or(8448363262698333288);
    let biomes: Vec<String> = a[3..].to_vec();
    let registry = Box::leak(Box::new(data::load_registry(root)?));
    // The mods' data packs, as the game feeds them: every `data/<ns>/<kind>/` file the
    // generator reads (biome placement pools, biomes, features...), and the enabled mods.
    let mut ov = WorldgenOverrides::default();
    let mut files = Vec::new();
    // Extra packs (PACKS=dir:dir, each holding `data/`), as the game reads mod packages.
    let packs: Vec<std::path::PathBuf> = std::env::var("PACKS")
        .unwrap_or_default()
        .split(':')
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from)
        .collect();
    let mut stack = vec![root.join("data")];
    stack.extend(packs.iter().map(|p| p.join("data")));
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "json") {
                files.push(path);
            }
        }
    }
    files.sort();
    let mut read = 0;
    for path in &files {
        let base = std::iter::once(root)
            .chain(packs.iter().map(|p| p.as_path()))
            .find(|b| path.starts_with(b.join("data")))
            .unwrap();
        let rel = path.strip_prefix(base)?.to_string_lossy().replace('\\', "/");
        if matches!(
            ov.add_file("mods", &rel, || std::fs::read_to_string(path).ok()),
            horizon_world::worldgen::overrides::PackFile::Read
        ) {
            read += 1;
        }
    }
    let enabled: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("horizon-enabled-mods.json"))?)?;
    // `{"mod_id": "both" | "client" | "server", ...}`
    let mods: std::collections::BTreeMap<String, bool> = enabled
        .as_object()
        .map(|o| o.keys().map(|k| (k.clone(), true)).collect())
        .unwrap_or_default();
    eprintln!("data files read: {read} of {}; mods: {}", files.len(), mods.len());
    ov.set_mods(mods);
    let left_out = ov.finish(|_| false);
    if !left_out.is_empty() {
        eprintln!("left out: {left_out:?}");
    }
    let data = GeneratorData::load_with(&root.join("worldgen"), registry, &ov)?;
    let generator = OverworldGenerator::for_dimension(data, seed, "minecraft:normal", "minecraft:overworld")?;
    let mut worker = generator.worker();
    if biomes.first().is_some_and(|b| b == "--natural") {
        // Gensokyo's own reachability check: a wide grid of climate samples, counted by mod.
        let points: Vec<_> = (0..65536)
            .flat_map(|i| [16, 32, 48].map(|y| [(i % 256 - 128) * 256, y, (i / 256 - 128) * 256]))
            .collect();
        let mut counts = std::collections::BTreeMap::new();
        for b in worker.noise_biomes(&points).into_iter().flatten() {
            let ns = b.split(':').next().unwrap_or("").to_owned();
            *counts.entry(ns).or_insert(0usize) += 1;
            if b.starts_with("horizon_gensokyo_legacy:") {
                *counts.entry(b).or_insert(0usize) += 1;
            }
        }
        println!("NATURAL {counts:#?}");
        return Ok(());
    }
    let mut missing = 0;
    for id in &biomes {
        let allowed = |name: &str| name == id;
        let mut found = None;
        let extra: Vec<(i32, i32)> = std::env::var("EXTRA")
            .unwrap_or_default()
            .split(',')
            .filter_map(|p| p.split_once('/'))
            .map(|(r, s)| (r.parse().unwrap(), s.parse().unwrap()))
            .collect();
        for &(radius, step) in PASSES.iter().chain(extra.iter()) {
            let search = BiomeSearch {
                allowed: &allowed,
                origin: [0, 64, 0],
                radius,
                horizontal: step,
                vertical: 128,
                min_y: -64,
                max_y: 320,
            };
            if let Some(hit) = worker.find_closest_biome(&search) {
                found = Some((radius, hit));
                break;
            }
        }
        match found {
            Some((radius, (name, [x, y, z]))) => {
                // The found column really is that biome when sampled on its own.
                let check = worker.noise_biomes(&[[x >> 2, y >> 2, z >> 2]]);
                println!(
                    "FOUND {id} at {x} {y} {z} ({} blocks, pass {radius}) sample={:?} name={name}",
                    ((x as f64).hypot(z as f64)).round(),
                    check.first().cloned().flatten()
                );
            }
            None => {
                missing += 1;
                println!("MISSING {id}");
            }
        }
    }
    println!("{} of {} found", biomes.len() - missing, biomes.len());
    Ok(())
}
