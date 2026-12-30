// What each gun is: the `Gun` struct, `data/<ns>/guns/*.json` loading and the item -> gun lookup.
// Linked to: gun_types (presets), firing, flight, magazine, tooltip, mobs, mannequin.

use super::*;

// Data of a gun, read from `data/<namespace>/guns/<gun>.json` on every world data reload (a datapack
// or add-on adds or replaces a gun with one file). The file name is the gun's item id: `musket.json` in
// `data/scguns/guns/` applies to `scguns:musket`. Every field is optional (defaults apply). Client-only values
// live in the animation files (`assets/.../gun_animations`): zoom, camera recoil and poses.
pub(super) struct Gun {
    // Gun id: that of the item and of the file.
    pub(super) id: String,
    // The only ammo accepted (`ammo` field); without it, every ammo that fits the `type`.
    pub(super) ammo: Option<String>,
    pub(super) kind: Option<String>,
    // Total damage of the shot (split between pellets).
    pub(super) damage: f64,
    // Durability spent per shot. Each gun's total is in the item JSON (minecraft:max_damage).
    pub(super) wear: i32,
    // Interval between shots of one magazine (rate), how many shots it holds (magazine) and reload time
    // (reload), all in ticks.
    pub(super) rate: i32,
    pub(super) magazine: u8,
    pub(super) reload: i32,
    // Bullets per shot (pellets) and their spread, in degrees.
    pub(super) pellets: u8,
    pub(super) spread: f64,
    // Initial bullet speed in blocks per tick and how many ticks it lasts.
    pub(super) speed: f64,
    pub(super) life: u32,
    // How much the bullet drops, blocks per tick each tick (0: flies straight, as in the original).
    pub(super) gravity: f64,
    // Heavy gun: also breaks the blocks of the tag scguns:bullet_heavy_only.
    pub(super) heavy: bool,
    // Ticks in hand before the first shot, targets a bullet goes through, and recoil factor when crouching still.
    pub(super) draw: i32,
    pub(super) pierce: u8,
    pub(super) steady: f64,
    // Against a shield: durability a shot costs and chance (0 to 1) of disabling it, like an axe.
    pub(super) shield_wear: i32,
    pub(super) shield_disable: f64,
    // Damage falloff over distance from the shooter: full up to `falloff_start` blocks, then curves down
    // until `falloff_end` blocks, where it stays at `falloff_min` of the damage.
    pub(super) falloff_start: f64,
    pub(super) falloff_end: f64,
    pub(super) falloff_min: f64,
    // Gun sounds (the file's `sounds` block): shot, reload and after-shot ones.
    pub(super) sounds: GunSounds,
    // Shot particles (flash and smoke) and the muzzle point adjustment they come from.
    pub(super) particles: GunParticles,
}

// Ammo of a gun without the `ammo` field.
pub(super) const DEFAULT_AMMO: &str = "scguns:powder_and_ball";

// Guns read from data, by id (`scguns:musket`).
pub(super) static GUNS: RwLock<BTreeMap<String, Arc<Gun>>> = RwLock::new(BTreeMap::new());

// Builds a gun from the file; a missing or unusable field takes the default (no falloff, 1 shot, 1 pellet).
pub(super) fn read_gun(id: &str, json: &Value) -> Gun {
    let number = |key: &str, default: f64| json.get(key).and_then(Value::as_f64).unwrap_or(default);
    let fall = |key: &str, default: f64| {
        json.get("falloff")
            .and_then(|object| object.get(key))
            .and_then(Value::as_f64)
            .unwrap_or(default)
    };
    let start = fall("start", 1000.0);
    Gun {
        id: id.to_string(),
        ammo: json.get("ammo").and_then(Value::as_str).map(str::to_string),
        kind: json.get("type").and_then(Value::as_str).map(str::to_string),
        damage: number("damage", 10.0),
        wear: number("wear", 1.0) as i32,
        rate: number("rate", 6.0) as i32,
        magazine: number("magazine", 1.0).clamp(1.0, 255.0) as u8,
        reload: number("reload", 50.0) as i32,
        pellets: number("pellets", 1.0).clamp(1.0, 255.0) as u8,
        spread: number("spread", 0.0),
        speed: number("speed", 5.0).max(0.1),
        life: number("life", 40.0).max(1.0) as u32,
        gravity: number("gravity", 0.0).clamp(0.0, 1.0),
        heavy: json["heavy"].as_bool().unwrap_or(false),
        draw: json["draw"].as_i64().unwrap_or(0).clamp(0, 200) as i32,
        pierce: json["pierce"].as_u64().unwrap_or(0).min(8) as u8,
        steady: json["steady"].as_f64().unwrap_or(1.0).clamp(0.0, 1.0),
        shield_wear: json["shield"]["wear"].as_i64().unwrap_or(5).clamp(0, 1000) as i32,
        shield_disable: json["shield"]["disable_chance"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0),
        falloff_start: start,
        falloff_end: fall("end", 2000.0).max(start + 0.01),
        falloff_min: fall("min", 1.0),
        sounds: GunSounds::read(json),
        particles: GunParticles::read(json),
    }
}

// Reader of the `data/*/guns` folder, registered in lib.rs: loads the guns on every data reload.
pub(super) struct Listener;

impl ServerReloadListener for Listener {
    fn prepare(
        &self,
        context: &ServerReloadContext,
    ) -> Result<Box<dyn ReloadApply>, ReloadResourceError> {
        let mut guns = BTreeMap::new();
        for id in context.list() {
            // A file that fails to read is left out; the rest goes on.
            let Some(json) = context
                .read(id)
                .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
            else {
                continue;
            };
            let key = format!("{}:{}", id.namespace(), id.path());
            guns.insert(key.clone(), Arc::new(read_gun(&key, &gun_types::expand(&json))));
        }
        Ok(<dyn ReloadApply>::new(move || {
            *GUNS.write_guard() = guns;
            ITEMS.guard().clear();
        }))
    }
}

pub fn register(event: &mut AddServerReloadListenersEvent<'_>) {
    ammo::register(event);
    if let (Ok(id), Ok(converter)) = (
        Identifier::parse("scguns:guns"),
        FileToIdConverter::json("guns"),
    ) {
        let _ = event.listeners.add_listener(id, converter, Arc::new(Listener));
    }
}

// The loaded data of the gun item in hand, if it is one (server).
// Gun items already resolved (item key and gun), rebuilt when data reloads.
pub(super) static ITEMS: Mutex<Vec<(ItemKey, Arc<Gun>)>> = Mutex::new(Vec::new());

// The vanilla crossbow's key, looked up once instead of for every item that is not a gun.
static CROSSBOW: Mutex<Option<ItemKey>> = Mutex::new(None);

pub(super) fn gun_for(host: &dyn Host, stack: &ItemStack) -> Option<Arc<Gun>> {
    let key = |name: &str| Identifier::parse(name).ok().and_then(|id| host.item_key(&id));
    {
        let mut items = ITEMS.guard();
        if items.is_empty() {
            *items = GUNS
                .read_guard()
                .values()
                .filter_map(|gun| Some((key(&gun.id)?, gun.clone())))
                .collect();
        }
        if let Some((_, gun)) = items.iter().find(|(item, _)| *item == stack.item()) {
            return Some(gun.clone());
        }
    }
    // Only a crossbow can be a disguised gun; other items do not even have their data read.
    {
        let mut crossbow = CROSSBOW.guard();
        if crossbow.is_none() {
            *crossbow = key("minecraft:crossbow");
        }
        if *crossbow != Some(stack.item()) {
            return None;
        }
    }
    let tag = mobs::disguised_as(stack)?;
    GUNS.read_guard()
        .values()
        .find(|gun| tag == Tag::String(gun.id.as_str().into()))
        .cloned()
}

// How many rounds the gun has loaded (custom_data.loaded).
pub(super) fn loaded(stack: &ItemStack) -> i32 {
    let Some(components) = stack.components() else {
        return 0;
    };
    let nbt = components.as_nbt();
    let Some(Tag::Compound(data)) = nbt.get(&"minecraft:custom_data".into()) else {
        return 0;
    };
    match data.get(&"loaded".into()) {
        Some(Tag::Int(count)) => *count,
        _ => 0,
    }
}

// The same gun with `count` rounds loaded, keeping the rest of custom_data.
pub(super) fn with_loaded(stack: &ItemStack, count: i32, round: Option<&str>) -> Option<ItemStack> {
    let mut data = crate::blueprint::stored_data(stack);
    data.insert("loaded".into(), Tag::Int(count));
    if let Some(round) = round {
        ammo::mark(&mut data, round);
    }
    let mut patch = Compound::new();
    patch.insert("minecraft:custom_data".into(), Tag::Compound(data));
    let mut new = stack.clone();
    new.apply_components(&patch).ok()?;
    Some(new)
}
