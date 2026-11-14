//! Nature's Compass for Horizon: a port of Nature's Compass by ChaosTheDude (CC BY-NC-SA 4.0).
//!
//! Right-click the compass for the biome screen: every biome of the world, vanilla's and the mods',
//! in a list that scrolls, with a search field and sorting by name or by mod. Pick one and the
//! server looks for the nearest of it from where you stand (the game's own biome search, as
//! `/locate biome`). The compass then points at it, as a lodestone compass points at its
//! lodestone, and while you hold it the line over the hotbar gives the biome, its coordinates, how
//! far it is and which way to turn. Without the screen (a client that can't open it) a chest menu
//! of the biomes, paged, does the same.

mod ui;

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use horizon_client::mod_api::{
    ClientTickPostEvent, Flow, Hooks, Host, InventoryTickEvent, ItemStack, MenuClickedEvent,
    MenuClosedEvent, NativeServerPlayer, NetFromClientEvent, NetFromServerEvent,
    ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent,
    ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent,
    ScreenRenderPostEvent, ServerTickEvent, StackData, Tag, Text, UseItemEvent,
};

use ui::{COMPASS, MOD_ID, UI, Ui};

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Mod)
}

struct Mod;
const TRACKER: &str = "minecraft:lodestone_tracker";
const CUSTOM: &str = "minecraft:custom_data";

/// Biomes a player can't find from the Overworld are still listed: `/locate biome` looks in the
/// player's own dimension, so a Nether biome is found from the Nether.
const VANILLA: &[&str] = &[
    "badlands", "bamboo_jungle", "beach", "birch_forest", "cherry_grove", "cold_ocean", "dappled_forest",
    "dark_forest", "deep_cold_ocean", "deep_dark", "deep_frozen_ocean", "deep_lukewarm_ocean", "deep_ocean",
    "desert", "dripstone_caves", "eroded_badlands", "flower_forest", "forest", "frozen_ocean", "frozen_peaks",
    "frozen_river", "grove", "ice_spikes", "jagged_peaks", "jungle", "lukewarm_ocean", "lush_caves",
    "mangrove_swamp", "meadow", "mushroom_fields", "ocean", "old_growth_birch_forest", "old_growth_pine_taiga",
    "old_growth_spruce_taiga", "pale_garden", "plains", "river", "savanna", "savanna_plateau", "snowy_beach",
    "snowy_plains", "snowy_slopes", "snowy_taiga", "sparse_jungle", "stony_peaks", "stony_shore", "sulfur_caves",
    "sunflower_plains", "swamp", "taiga", "warm_ocean", "windswept_forest", "windswept_gravelly_hills",
    "windswept_hills", "windswept_savanna", "wooded_badlands", "basalt_deltas", "crimson_forest",
    "nether_wastes", "soul_sand_valley", "warped_forest", "end_barrens", "end_highlands", "end_midlands",
    "small_end_islands", "the_end",
];

// ---- Biome names and icons ----

/// `minecraft:old_growth_pine_taiga` -> "Old Growth Pine Taiga".
fn pretty(id: &str) -> String {
    let path = id.split(':').nth(1).unwrap_or(id);
    path.split(['_', '/'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The mod a biome comes from, by its namespace: `biomesoplenty:crag` -> "Biomes O' Plenty".
fn source(id: &str) -> String {
    match id.split(':').next().unwrap_or("") {
        "minecraft" => "Minecraft".to_owned(),
        "biomesoplenty" => "Biomes O' Plenty".to_owned(),
        "terralith" => "Terralith".to_owned(),
        "byg" => "Oh The Biomes You'll Go".to_owned(),
        "regions_unexplored" => "Regions Unexplored".to_owned(),
        ns => pretty(&format!("x:{ns}")),
    }
}

/// An item that looks like the biome, by the words in its name.
fn icon(id: &str) -> &'static str {
    let p = id.split(':').nth(1).unwrap_or(id);
    let has = |w: &str| p.contains(w);
    if has("warm_ocean") || has("coral") { return "minecraft:brain_coral_block" }
    if has("frozen_ocean") || has("frozen_river") || has("ice") || has("glacier") { return "minecraft:packed_ice" }
    if has("ocean") || has("sea") { return "minecraft:prismarine" }
    if has("river") || has("lake") || has("pond") { return "minecraft:water_bucket" }
    if has("beach") || has("shore") || has("dune") { return "minecraft:sand" }
    if has("mushroom") || has("fungal") { return "minecraft:red_mushroom_block" }
    if has("crimson") { return "minecraft:crimson_nylium" }
    if has("warped") { return "minecraft:warped_nylium" }
    if has("basalt") { return "minecraft:basalt" }
    if has("soul") { return "minecraft:soul_sand" }
    if has("nether") { return "minecraft:netherrack" }
    if has("end") && !has("tender") { return "minecraft:end_stone" }
    if has("void") { return "minecraft:black_concrete" }
    if has("deep_dark") || has("sculk") { return "minecraft:sculk" }
    if has("lush") { return "minecraft:moss_block" }
    if has("dripstone") { return "minecraft:pointed_dripstone" }
    if has("sulfur") { return "minecraft:yellow_concrete_powder" }
    if has("cave") { return "minecraft:stone" }
    if has("badlands") || has("mesa") || has("canyon") { return "minecraft:red_sand" }
    if has("desert") || has("dry") || has("waste") { return "minecraft:cactus" }
    if has("savanna") || has("steppe") || has("outback") { return "minecraft:acacia_sapling" }
    if has("jungle") || has("rainforest") || has("tropic") { return "minecraft:jungle_sapling" }
    if has("bamboo") { return "minecraft:bamboo" }
    if has("mangrove") { return "minecraft:mangrove_propagule" }
    if has("swamp") || has("bog") || has("marsh") || has("wetland") || has("bayou") || has("fen") { return "minecraft:lily_pad" }
    if has("cherry") || has("sakura") || has("blossom") { return "minecraft:cherry_sapling" }
    if has("pale") { return "minecraft:pale_oak_sapling" }
    if has("dark") || has("dead") || has("spooky") { return "minecraft:dark_oak_sapling" }
    if has("birch") || has("aspen") { return "minecraft:birch_sapling" }
    if has("snow") || has("frozen") || has("tundra") || has("cold") || has("alp") { return "minecraft:snow_block" }
    if has("peak") || has("slope") || has("mountain") || has("crag") || has("stony") || has("highland") { return "minecraft:stone" }
    if has("windswept") || has("hill") || has("gravel") { return "minecraft:gravel" }
    if has("taiga") || has("pine") || has("spruce") || has("conifer") || has("grove") || has("boreal") { return "minecraft:spruce_sapling" }
    if has("flower") || has("lavender") || has("field") || has("orchard") || has("meadow") { return "minecraft:poppy" }
    if has("forest") || has("wood") || has("thicket") { return "minecraft:oak_sapling" }
    if has("plain") || has("prairie") || has("grass") || has("pasture") || has("shrub") { return "minecraft:short_grass" }
    "minecraft:grass_block"
}

/// Every biome the world has, in name order: what the game names by id, else vanilla's.
fn biome_list(host: &dyn Host) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    let mut misses = 0;
    for id in 0..4096u16 {
        match host.biome_name(id) {
            Some(name) => {
                misses = 0;
                list.push(name.to_owned());
            }
            None => {
                misses += 1;
                if misses > 64 {
                    break;
                }
            }
        }
    }
    if list.is_empty() {
        list = VANILLA.iter().map(|b| format!("minecraft:{b}")).collect();
    }
    list.retain(|b| b != "minecraft:the_void");
    list.sort_by_key(|b| pretty(b).to_lowercase());
    list.dedup();
    list
}

// ---- The menu ----

const PER_PAGE: usize = 45;
const PREV: usize = 45;
const INFO: usize = 49;
const NEXT: usize = 53;

fn named(item: &str, name: String) -> ItemStack {
    let mut stack = ItemStack::new(item, 1);
    let data = StackData { custom_name: Some(Tag::String(name.as_str().into())), ..StackData::default() };
    stack.extra = Some(Box::new(data));
    stack
}

fn page_items(list: &[String], page: usize) -> Vec<Option<ItemStack>> {
    let pages = list.len().div_ceil(PER_PAGE).max(1);
    let mut items: Vec<Option<ItemStack>> = vec![None; 54];
    for (i, b) in list.iter().skip(page * PER_PAGE).take(PER_PAGE).enumerate() {
        items[i] = Some(named(icon(b), pretty(b)));
    }
    if page > 0 {
        items[PREV] = Some(named("minecraft:arrow", "Previous page".to_owned()));
    }
    if page + 1 < pages {
        items[NEXT] = Some(named("minecraft:spectral_arrow", "Next page".to_owned()));
    }
    items[INFO] = Some(named(COMPASS, format!("Select a biome  (page {} of {pages})", page + 1)));
    items
}

/// A player's open biome menu: its window, the biomes and the page shown.
struct Open {
    window: i32,
    list: Vec<String>,
    page: usize,
}

static OPEN: LazyLock<Mutex<HashMap<u128, Open>>> = LazyLock::new(Default::default);
/// Menus asked for, opened on the next server tick (not inside the player's own click).
static PENDING: Mutex<Vec<u128>> = Mutex::new(Vec::new());
/// Searches asked for: who, and which biome.
static SEARCHES: Mutex<Vec<(u128, String)>> = Mutex::new(Vec::new());

/// What a search found, waiting to be written on the player's held compass.
#[derive(Clone, Debug, PartialEq)]
struct Found {
    biome: String,
    dimension: String,
    x: i32,
    y: i32,
    z: i32,
}

static FOUND: LazyLock<Mutex<HashMap<u128, (Found, u32)>>> = LazyLock::new(Default::default);

static LAST_CLICK: LazyLock<Mutex<HashMap<u128, Instant>>> = LazyLock::new(Default::default);

fn fresh_click(player: u128) -> bool {
    let Ok(mut clicks) = LAST_CLICK.lock() else { return true };
    let now = Instant::now();
    let fresh = clicks.get(&player).is_none_or(|at| now.duration_since(*at) >= Duration::from_millis(250));
    clicks.insert(player, now);
    fresh
}

fn player_named(host: &dyn Host, uuid: u128) -> Option<NativeServerPlayer> {
    host.server_players().into_iter().find(|p| p.uuid == uuid)
}

// ---- Searching ----

/// `[x, y, z]` (or `[x, ~, z]`) in a locate answer.
fn parse_coords(line: &str) -> Option<(i32, Option<i32>, i32)> {
    let open = line.find('[')?;
    let close = open + line[open..].find(']')?;
    let parts: Vec<&str> = line[open + 1..close].split(',').map(str::trim).collect();
    if parts.len() != 3 {
        return None;
    }
    let x = parts[0].parse().ok()?;
    let z = parts[2].parse().ok()?;
    Some((x, parts[1].parse().ok(), z))
}

/// The coordinates in a locate answer's component (as JSON): the arguments of its
/// `chat.coordinates` part, whatever language the server has (or hasn't) loaded.
fn coords_in_component(json: &str) -> Option<(i32, Option<i32>, i32)> {
    let at = json.find("\"chat.coordinates\"")?;
    // The object holding it: its `with` may come before or after its `translate`.
    let b = json.as_bytes();
    let (mut depth, mut start) = (0i32, None);
    for i in (0..at).rev() {
        match b[i] {
            b'}' | b']' => depth += 1,
            b'{' | b'[' if depth > 0 => depth -= 1,
            b'{' => {
                start = Some(i);
                break;
            }
            _ => {}
        }
    }
    let object = &json[start?..];
    let with = object.find("\"with\"")?;
    let rest = &object[with + 6..];
    let open = rest.find('[')?;
    let mut depth = 0;
    let mut end = None;
    for (i, c) in rest[open..].char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(open + i);
                    break;
                }
            }
            _ => {}
        }
    }
    let args = &rest[open + 1..end?];
    // The three arguments: numbers or `~`, bare or in strings, maybe in `{"text": ...}` objects.
    let mut found: Vec<Option<i32>> = Vec::new();
    let b = args.as_bytes();
    let mut i = 0;
    while i < b.len() && found.len() < 3 {
        let c = b[i];
        if c == b'~' {
            found.push(None);
            i += 1;
        } else if c == b'-' || c.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            found.push(args[start..i].parse().ok());
        } else {
            i += 1;
        }
    }
    match found.as_slice() {
        [Some(x), y, Some(z)] => Some((*x, *y, *z)),
        _ => None,
    }
}

/// The nearest `biome` from `at` in `dimension`: the game's `/locate biome` (its biome search), run
/// as the console. The coordinates are read from the answer's own parts, not its wording.
fn locate(host: &mut dyn Host, dimension: &str, at: [i32; 3], biome: &str) -> Option<Found> {
    let answer = host.run_command_captured(&format!(
        "execute in {dimension} positioned {} {} {} run locate biome {biome}",
        at[0], at[1], at[2]
    ));
    if !answer.ran {
        return None;
    }
    let found = answer
        .output
        .iter()
        .find_map(|line| coords_in_component(&line.component().to_string()).or_else(|| parse_coords(&line.plain())))?;
    let (x, y, z) = found;
    Some(Found { biome: biome.to_owned(), dimension: dimension.to_owned(), x, y: y.unwrap_or(at[1]), z })
}

// ---- The compass's own data ----

fn tracker_tag(f: &Found) -> Tag {
    Tag::compound([
        (
            "target",
            Tag::compound([
                ("dimension", Tag::String(f.dimension.as_str().into())),
                ("pos", Tag::IntArray(vec![f.x, f.y, f.z])),
            ]),
        ),
        // Not tracked: no lodestone has to stay there.
        ("tracked", Tag::Byte(0)),
    ])
}

fn custom_tag(f: &Found) -> Tag {
    Tag::compound([(
        "naturescompass",
        Tag::compound([
            ("biome", Tag::String(f.biome.as_str().into())),
            ("dimension", Tag::String(f.dimension.as_str().into())),
            ("x", Tag::Int(f.x)),
            ("y", Tag::Int(f.y)),
            ("z", Tag::Int(f.z)),
        ]),
    )])
}

fn text_of(t: Option<&Tag>) -> Option<String> {
    match t? {
        Tag::String(s) => Some(String::from_utf16_lossy(&s.0)),
        _ => None,
    }
}

fn int_of(t: Option<&Tag>) -> Option<i32> {
    match t? {
        Tag::Int(v) => Some(*v),
        Tag::Short(v) => Some(i32::from(*v)),
        Tag::Byte(v) => Some(i32::from(*v)),
        Tag::Long(v) => i32::try_from(*v).ok(),
        _ => None,
    }
}

/// The target a compass stack holds, from its custom data.
fn found_on(stack: &ItemStack) -> Option<Found> {
    let data = stack.data()?.other(CUSTOM)?;
    fn field<'a>(c: &'a Tag, key: &str) -> Option<&'a Tag> {
        let Tag::Compound(map) = c else { return None };
        map.iter().find(|(k, _)| String::from_utf16_lossy(&k.0) == key).map(|(_, v)| v)
    }
    let nc = field(data, "naturescompass")?;
    let get = |k: &str| field(nc, k);
    Some(Found {
        biome: text_of(get("biome"))?,
        dimension: text_of(get("dimension"))?,
        x: int_of(get("x"))?,
        y: int_of(get("y")).unwrap_or(64),
        z: int_of(get("z"))?,
    })
}

/// Which way to turn: an arrow for the target's bearing relative to where the player looks.
fn arrow(position: [f64; 3], yaw: f32, f: &Found) -> &'static str {
    let dx = f64::from(f.x) + 0.5 - position[0];
    let dz = f64::from(f.z) + 0.5 - position[2];
    // Minecraft's yaw: 0 looks south (+z), 90 west (-x).
    let bearing = (-dx).atan2(dz).to_degrees();
    let rel = (bearing - f64::from(yaw)).rem_euclid(360.0);
    const ARROWS: [&str; 8] = ["\u{2191}", "\u{2197}", "\u{2192}", "\u{2198}", "\u{2193}", "\u{2199}", "\u{2190}", "\u{2196}"];
    ARROWS[(((rel + 22.5) / 45.0) as usize) % 8]
}

static HUD_TICK: Mutex<u32> = Mutex::new(0);

/// Whether the screen open is this mod's own.
fn ours(host: &dyn Host, id: &str) -> bool {
    id == "mod" && host.mod_screen() == Some(MOD_ID)
}

fn blink() -> bool {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    ms / 500 % 2 == 0
}

impl Mod {
    fn open(&self, host: &mut dyn Host, uuid: u128, page: usize, list: Option<Vec<String>>) {
        let list = list.unwrap_or_else(|| biome_list(host));
        let items = page_items(&list, page);
        let Some(window) = host.open_menu(uuid, 6, Text::literal("Nature's Compass"), items) else { return };
        if let Ok(mut open) = OPEN.lock() {
            open.insert(uuid, Open { window, list, page });
        }
    }

    fn search(&self, host: &mut dyn Host, uuid: u128, biome: String) {
        let Some(player) = player_named(host, uuid) else { return };
        let at = player.position.map(|v| v.floor() as i32);
        host.action_bar(uuid, Text::literal(format!("Searching for {}...", pretty(&biome))));
        match locate(host, &player.dimension, at, &biome) {
            Some(found) => {
                let d = (f64::from(found.x) - player.position[0]).hypot(f64::from(found.z) - player.position[2]);
                host.tell(
                    uuid,
                    Text::literal(format!(
                        "Nature's Compass: {} found at {}, {} ({} blocks away)",
                        pretty(&found.biome),
                        found.x,
                        found.z,
                        d.round() as i64
                    )),
                );
                if let Ok(mut f) = FOUND.lock() {
                    f.insert(uuid, (found, 0));
                }
            }
            None => {
                host.tell(uuid, Text::literal(format!("Nature's Compass: no {} found nearby", pretty(&biome))));
            }
        }
    }

    /// Over the hotbar of every player holding a compass that has found something.
    fn hud(&self, host: &mut dyn Host) {
        for player in host.server_players() {
            let Some(stack) = host.held_stack(player.uuid) else { continue };
            if &*stack.item != COMPASS {
                continue;
            }
            let Some(f) = found_on(&stack) else { continue };
            if f.dimension != player.dimension {
                host.action_bar(player.uuid, Text::literal(format!("{}: in another dimension", pretty(&f.biome))));
                continue;
            }
            let d = (f64::from(f.x) + 0.5 - player.position[0]).hypot(f64::from(f.z) + 0.5 - player.position[2]);
            let line = if d < 8.0 {
                format!("{}: you are here ({}, {})", pretty(&f.biome), f.x, f.z)
            } else {
                format!("{} {}  {}, {}  ({} blocks)", arrow(player.position, player.yaw, &f), pretty(&f.biome), f.x, f.z, d.round() as i64)
            };
            host.action_bar(player.uuid, Text::literal(line));
        }
    }
}

impl Hooks for Mod {
    /// Right-click the compass: the biome menu opens.
    fn use_item(&self, host: &mut dyn Host, event: &mut UseItemEvent<'_>) -> Flow {
        if &*event.stack.item != COMPASS {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        if fresh_click(player.uuid)
            && let Ok(mut pending) = PENDING.lock()
        {
            pending.push(player.uuid);
        }
        Flow::Cancel
    }

    fn menu_clicked(&self, host: &mut dyn Host, event: &mut MenuClickedEvent) {
        let Ok(slot) = usize::try_from(event.slot) else { return };
        let action = OPEN.lock().ok().and_then(|open| {
            let o = open.get(&event.uuid)?;
            if o.window != event.window {
                return None;
            }
            let pages = o.list.len().div_ceil(PER_PAGE).max(1);
            match slot {
                PREV if o.page > 0 => Some(Err((o.page - 1, o.list.clone()))),
                NEXT if o.page + 1 < pages => Some(Err((o.page + 1, o.list.clone()))),
                s if s < PER_PAGE => o.list.get(o.page * PER_PAGE + s).cloned().map(Ok),
                _ => None,
            }
        });
        match action {
            Some(Ok(biome)) => {
                host.close_menu(event.uuid);
                if let Ok(mut s) = SEARCHES.lock() {
                    s.push((event.uuid, biome));
                }
            }
            Some(Err((page, list))) => {
                let items = page_items(&list, page);
                host.set_menu_items(event.uuid, items);
                if let Ok(mut open) = OPEN.lock()
                    && let Some(o) = open.get_mut(&event.uuid)
                {
                    o.page = page;
                }
            }
            None => {}
        }
    }

    /// The biome screen chose a biome: search for it.
    fn net_from_client(&self, host: &mut dyn Host, event: &mut NetFromClientEvent<'_>) {
        if event.channel != ui::SEARCH {
            return;
        }
        let Ok(biome) = std::str::from_utf8(event.data) else { return };
        let known = biome_list(host);
        if known.iter().any(|b| b == biome)
            && let Ok(mut s) = SEARCHES.lock()
        {
            s.push((event.player, biome.to_owned()));
        }
    }

    /// The server sends the biomes: the screen opens with them.
    fn net_from_server(&self, host: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel != ui::OPEN {
            return;
        }
        let Some((biomes, current)) = ui::decode_open(event.data) else { return };
        if let Ok(mut u) = UI.lock() {
            *u = Ui::Open(ui::Screen::new(biomes, current));
        }
        if host.mod_screen() != Some(MOD_ID)
            && !host.mod_screen_open(MOD_ID)
            && let Ok(mut u) = UI.lock()
        {
            *u = Ui::Closed;
        }
    }

    /// Sends what the screen chose, closes it after, and forgets a screen Escape closed.
    fn client_tick_post(&self, host: &mut dyn Host, _: &mut ClientTickPostEvent) {
        let out = ui::OUTBOX.lock().map(|mut o| std::mem::take(&mut *o)).unwrap_or_default();
        for (channel, data) in out.messages {
            let _ = host.net_send_to_server(channel, &data);
        }
        if out.close {
            host.mod_screen_close(MOD_ID);
        }
        if host.mod_screen() != Some(MOD_ID)
            && let Ok(mut u) = UI.lock()
        {
            *u = Ui::Closed;
        }
    }

    fn screen_render_post(&self, host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>) {
        if ours(host, event.screen.id) {
            ui::draw(host, event.batch, event.screen.rect, event.screen.mouse, blink());
        }
    }

    fn screen_char_typed_pre(&self, host: &dyn Host, event: &mut ScreenCharTypedPreEvent<'_>) -> Flow {
        if !ours(host, event.screen.id) {
            return Flow::Continue;
        }
        ui::typed(event.screen.rect, event.c);
        Flow::Cancel
    }

    /// Every key but Escape is the screen's: the inventory key doesn't close it while typing.
    fn screen_key_pressed_pre(&self, host: &dyn Host, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
        if !ours(host, event.screen.id) || event.key == "key.keyboard.escape" {
            return Flow::Continue;
        }
        ui::key(event.screen.rect, event.key);
        Flow::Cancel
    }

    fn screen_mouse_button_pressed_pre(&self, host: &dyn Host, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
        if !ours(host, event.screen.id) {
            return Flow::Continue;
        }
        ui::pressed(event.screen.rect, event.screen.mouse, event.button);
        Flow::Cancel
    }

    fn screen_mouse_button_released_pre(&self, host: &dyn Host, event: &mut ScreenMouseButtonReleasedPreEvent<'_>) -> Flow {
        if !ours(host, event.screen.id) {
            return Flow::Continue;
        }
        ui::released();
        Flow::Cancel
    }

    fn screen_mouse_dragged_pre(&self, host: &dyn Host, event: &mut ScreenMouseDraggedPreEvent<'_>) -> Flow {
        if !ours(host, event.screen.id) {
            return Flow::Continue;
        }
        ui::dragged(event.screen.rect, event.screen.mouse);
        Flow::Cancel
    }

    fn screen_mouse_scrolled_pre(&self, host: &dyn Host, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        if !ours(host, event.screen.id) {
            return Flow::Continue;
        }
        ui::scrolled(event.screen.rect, event.scroll[1]);
        Flow::Cancel
    }

    fn menu_closed(&self, _: &mut dyn Host, event: &mut MenuClosedEvent) {
        if let Ok(mut open) = OPEN.lock()
            && open.get(&event.uuid).is_some_and(|o| o.window == event.window)
        {
            open.remove(&event.uuid);
        }
    }

    /// A search's result goes on the compass the player holds (or, failing that, the first one
    /// they carry): it then points there.
    fn inventory_tick(&self, host: &mut dyn Host, event: &mut InventoryTickEvent) {
        let Some(player) = host.acting_player() else { return };
        let pending = FOUND.lock().ok().and_then(|f| f.get(&player.uuid).cloned());
        let Some((found, waited)) = pending else { return };
        let Some(stack) = host.carried_stack(event.slot) else { return };
        if &*stack.item != COMPASS {
            return;
        }
        // Prefer the selected stack; after a second, any compass will do.
        if !event.selected && waited < 20 {
            if let Ok(mut f) = FOUND.lock()
                && let Some(e) = f.get_mut(&player.uuid)
            {
                e.1 += 1;
            }
            return;
        }
        let data = stack.data_mut();
        data.set_other(TRACKER, Some(tracker_tag(&found)));
        data.set_other(CUSTOM, Some(custom_tag(&found)));
        if let Ok(mut f) = FOUND.lock() {
            f.remove(&player.uuid);
        }
    }

    fn server_tick(&self, host: &mut dyn Host, _: &mut ServerTickEvent<'_>) {
        let pending: Vec<_> = PENDING.lock().map(|mut p| std::mem::take(&mut *p)).unwrap_or_default();
        for uuid in pending {
            // The biome screen; the chest menu for a client that can't take it.
            let list = biome_list(host);
            let current = host.held_stack(uuid).filter(|s| &*s.item == COMPASS).and_then(|s| found_on(&s)).map(|f| f.biome);
            if host.net_send_to_player(uuid, ui::OPEN, &ui::encode_open(&list, current.as_deref())).is_err() {
                self.open(host, uuid, 0, Some(list));
            }
        }
        let searches: Vec<_> = SEARCHES.lock().map(|mut s| std::mem::take(&mut *s)).unwrap_or_default();
        for (uuid, biome) in searches {
            self.search(host, uuid, biome);
        }
        let hud = HUD_TICK.lock().map(|mut t| {
            *t = (*t + 1) % 10;
            *t == 0
        });
        if hud.unwrap_or(false) {
            self.hud(host);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_read_well() {
        assert_eq!(pretty("minecraft:old_growth_pine_taiga"), "Old Growth Pine Taiga");
        assert_eq!(pretty("biomesoplenty:lavender_field"), "Lavender Field");
    }

    #[test]
    fn locate_answers_are_read() {
        assert_eq!(parse_coords("The nearest Plains is at [120, 64, -340] (362 blocks away)"), Some((120, Some(64), -340)));
        assert_eq!(parse_coords("The nearest Plains is at [-5, ~, 9] (10 blocks away)"), Some((-5, None, 9)));
        assert_eq!(parse_coords("Could not find"), None);
    }

    #[test]
    fn coordinates_come_from_the_answers_parts() {
        // As Text::translate writes it, with the language's text missing (only the key).
        let json = r#"{"translate":"commands.locate.biome.success","with":[{"text":"biomesoplenty:crag"},{"extra":[{"translate":"chat.coordinates","with":["-1234","88","5678"]},"]"],"text":"["},{"text":"5000"}]}"#;
        assert_eq!(coords_in_component(json), Some((-1234, Some(88), 5678)));
        let tilde = r#"{"translate":"chat.coordinates","with":[{"text":"12"},{"text":"~"},{"text":"-7"}]}"#;
        assert_eq!(coords_in_component(tilde), Some((12, None, -7)));
        // Exactly what Horizon's /locate biome answers (its plain text is only the key on a server).
        let real = r#"{"translate":"commands.locate.biome.success","with":[{"text":"biomesoplenty:crag"},{"click_event":{"action":"suggest_command","command":"/tp @s -1234 88 5678"},"color":"green","extra":[{"translate":"chat.coordinates","with":[-1234,88,5678]},{"text":"]"}],"hover_event":{"action":"show_text","value":{"translate":"chat.coordinates.tooltip"}},"text":"["},5000]}"#;
        assert_eq!(coords_in_component(real), Some((-1234, Some(88), 5678)));
        let with_first = r#"{"with":[{"text":"biomesoplenty:crag"},{"text":"[","extra":[{"with":["3","70","-4"],"translate":"chat.coordinates"},"]"]},"9"],"translate":"commands.locate.biome.success"}"#;
        assert_eq!(coords_in_component(with_first), Some((3, Some(70), -4)));
        assert_eq!(coords_in_component(r#"{"translate":"commands.locate.biome.not_found","with":["x"]}"#), None);
    }

    #[test]
    fn biomes_name_their_mod() {
        assert_eq!(source("biomesoplenty:crag"), "Biomes O' Plenty");
        assert_eq!(source("minecraft:plains"), "Minecraft");
        assert_eq!(source("cool_mod:x"), "Cool Mod");
    }

    #[test]
    fn pages_hold_45_biomes_and_their_buttons() {
        let list: Vec<String> = (0..100).map(|i| format!("minecraft:b{i:03}")).collect();
        let first = page_items(&list, 0);
        assert!(first[0].is_some() && first[44].is_some());
        assert!(first[PREV].is_none() && first[NEXT].is_some());
        let last = page_items(&list, 2);
        assert!(last[9].is_some() && last[10].is_none());
        assert!(last[PREV].is_some() && last[NEXT].is_none());
    }

    #[test]
    fn the_found_biome_survives_on_the_stack() {
        let f = Found { biome: "minecraft:plains".into(), dimension: "minecraft:overworld".into(), x: 10, y: 70, z: -20 };
        let mut stack = ItemStack::new(COMPASS, 1);
        stack.data_mut().set_other(CUSTOM, Some(custom_tag(&f)));
        assert_eq!(found_on(&stack), Some(f));
    }

    #[test]
    fn the_arrow_points_ahead_when_facing_the_target() {
        let at = [0.0, 64.0, 0.0];
        let f = Found { biome: "b".into(), dimension: "d".into(), x: 0, y: 64, z: 100 };
        assert_eq!(arrow(at, 0.0, &f), "\u{2191}"); // looking south, +z
        assert_eq!(arrow(at, 180.0, &f), "\u{2193}"); // looking north
        let east = Found { x: 100, z: 0, ..f.clone() };
        assert_eq!(arrow(at, 0.0, &east), "\u{2190}"); // east is on the left when facing south
    }
}
