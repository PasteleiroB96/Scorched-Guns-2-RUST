// Bullets in flight: movement, what they hit (shields, mobs, blocks) and damage falloff.
// Linked to: firing (creates them), headshot, impact, quirks, world, ammo.

use super::*;

// Bullets break blocks with hardness up to this value (torch 0, glass 0.3, rail 0.7), except those in the tag
// scguns:bullet_unbreakable (dirt, sand, leaves, plants...). Blocks a bullet passes through, like torches and
// rails, are only caught because the server checks its path every tick.
pub(super) const MAX_HARDNESS: f32 = 0.7;

pub(super) const BREAKABLE_EXCEPTIONS: &str = "scguns:bullet_unbreakable";

// Blocks only heavy guns break.
pub(super) const DAMAGE_TYPES: [&str; 5] = [
    "scguns:bullet_killed",
    "scguns:bullet_eliminated",
    "scguns:bullet_executed",
    "scguns:bullet_annihilated",
    "scguns:bullet_decimated",
];

pub(super) const ALWAYS_BREAKS: &str = "scguns:bullet_always_breaks";

pub(super) const HEAVY_ONLY: &str = "scguns:bullet_heavy_only";

// Distance between the points checked along the bullet's path, in blocks.
pub(super) const SWEEP_STEP: f64 = 0.5;

// A bullet in flight, computed by the server (not a game entity).
pub(super) struct Bullet {
    pub(super) owner: u128,
    // The mob that fired (none for a player's shot).
    pub(super) mob: Option<u32>,
    pub(super) dimension: String,
    pub(super) gun: Arc<Gun>,
    // Where it came from (for damage falloff) and where the tracer starts (the muzzle).
    pub(super) origin: [f64; 3],
    pub(super) muzzle: [f64; 3],
    pub(super) at: [f64; 3],
    pub(super) velocity: [f64; 3],
    pub(super) age: u32,
    // World clock when the bullet last moved: with the world frozen (/tick freeze) it waits.
    pub(super) clock: Option<i64>,
    // Ticks in a row with the clock stopped.
    pub(super) stalled: u8,
    // Targets it can still go through, and the one it just went through.
    pub(super) pierce: u8,
    pub(super) passed: Option<u128>,
    // Already entered water.
    pub(super) wet: bool,
    pub(super) ammo: Option<Arc<ammo::Ammo>>,
    // The shot it came from: a shield pays once per shot, not per pellet.
    pub(super) shot: u64,
    // Point blank damage of this bullet (the shot's total split between pellets).
    pub(super) damage: f32,
}

pub(super) static BULLETS: Mutex<Vec<Bullet>> = Mutex::new(Vec::new());

// (shot, target) pairs that already cost the shield.
pub(super) static SHIELDED: Seen = Seen::new();

// The axe penalty: 5 seconds.
pub(super) const SHIELD_COOLDOWN: i32 = 100;

// Whether the target catches the bullet on a shield: blocking and facing where it comes from. The mod decides by the
// bullet's direction (even works for your own shot), wears the shield and, depending on the gun, disables it.
pub(super) fn shield_stops(host: &mut dyn ServerHost, victim: EntityRef, bullet: &Bullet) -> bool {
    let Some(living) = host.living(victim) else {
        return false;
    };
    if living.is_blocking(host) != Some(true) {
        return false;
    }
    let Some(view) = victim.view_vector(host) else {
        return false;
    };
    // Only the horizontal direction counts, as in the game.
    if view[0] * bullet.velocity[0] + view[2] * bullet.velocity[2] >= 0.0 {
        return false;
    }
    let slot = match living.used_item_hand(host) {
        Some(Hand::Main) => EquipmentSlot::MainHand,
        _ => EquipmentSlot::OffHand,
    };
    let Some(uuid) = victim.uuid(host) else {
        return true;
    };
    if !SHIELDED.first(bullet.shot, uuid) {
        return true;
    }
    let shield = living.equipment(host, slot);
    let at = bullet.at;
    if let Some(level) = victim.level(host) {
        let spot = victim.eye_position(host).unwrap_or(at);
        let _ = level.play_sound(host, "minecraft:item.shield.block", spot, SoundSource::Players, 1.0, 1.0);
    }
    let _ = living.hurt_and_break(host, slot, bullet.gun.shield_wear);
    if random() < bullet.gun.shield_disable {
        if let (Some(shield), Some(player)) = (shield, host.player(uuid)) {
            let group = host.item_cooldown_group(&shield);
            let _ = player.set_item_cooldown(host, &group, SHIELD_COOLDOWN);
            let _ = living.release_using_item(host);
        }
    }
    true
}

// A bullet standing in the air: a short streak where it is, resent every tick.
pub(super) fn show_still(batch: &mut Batch, bullet: &Bullet) {
    let direction = normalize(bullet.velocity);
    batch.tracers.push((
        bullet.dimension.clone(),
        Tracer {
            from: std::array::from_fn(|axis| bullet.at[axis] - direction[axis] * 0.6),
            to: bullet.at,
            first: true,
            hit_block: false,
        },
    ));
}

// One flight tick: stops at the first wall (breaking fragile blocks) or first creature on the way. Returns
// whether the bullet goes on.
// A living entity nearby: reference, box and uuid.
pub(super) type Near = (EntityRef, [[f64; 3]; 2], Option<u128>);

// What the bullets of one batch (a shot, or a tick) share, so each pellet does not ask for everything again.
#[derive(Default)]
pub(super) struct Batch {
    // Blocks already checked with nothing fragile to break, and no water.
    pub(super) swept: BTreeSet<[i32; 3]>,
    pub(super) dry: BTreeSet<[i32; 3]>,
    // Blocks that already made sound, smoke and chips, and doors already forced.
    pub(super) struck: BTreeSet<[i32; 3]>,
    pub(super) doors: BTreeSet<[i32; 3]>,
    // The last entity search: the box and what was in it.
    pub(super) near: Option<([f64; 3], [f64; 3], Vec<Near>)>,
    // Head boxes already measured, by entity uuid.
    pub(super) heads: BTreeMap<u128, Option<[[f64; 3]; 2]>>,
    // Flight segments, by dimension, sent together at the end.
    pub(super) tracers: Vec<(String, Tracer)>,
}

impl Batch {
    // Living entities in the box; a bigger search serves the following pellets.
    pub(super) fn living(
        &mut self,
        host: &mut dyn ServerHost,
        level: LevelRef,
        low: [f64; 3],
        high: [f64; 3],
    ) -> &[Near] {
        let covered = self.near.as_ref().is_some_and(|(min, max, _)| {
            (0..3).all(|axis| min[axis] <= low[axis] && max[axis] >= high[axis])
        });
        if !covered {
            let low = low.map(|value| value - 3.0);
            let high = high.map(|value| value + 3.0);
            let mut found = Vec::new();
            for entity in level.entities_in(host, low, high).unwrap_or_default() {
                if host.living(entity).is_none() {
                    continue;
                }
                let Some(corners) = entity.bounding_box(host) else {
                    continue;
                };
                found.push((entity, corners, entity.uuid(host)));
            }
            self.near = Some((low, high, found));
        }
        self.near
            .as_ref()
            .map_or(&[][..], |(_, _, found)| found.as_slice())
    }

    pub(super) fn send(mut self, host: &mut dyn ServerHost) {
        while let Some((dimension, _)) = self.tracers.first().cloned() {
            let (here, rest): (Vec<_>, Vec<_>) = self
                .tracers
                .into_iter()
                .partition(|(other, _)| *other == dimension);
            self.tracers = rest;
            if let Some(level) = host.level(&dimension) {
                bullets::send(host, level, here.into_iter().map(|(_, tracer)| tracer).collect());
            }
        }
    }
}

pub(super) fn fly(host: &mut dyn ServerHost, bullet: &mut Bullet, batch: &mut Batch) -> bool {
    // The bullet goes on even if the shooter died or left.
    let Some(level) = host.level(&bullet.dimension) else {
        return false;
    };
    let from = bullet.at;
    // The first stretch always happens; afterwards, only when the world clock advances.
    let clock = level.game_time(host);
    if bullet.clock.is_some() && bullet.clock == clock {
        // One equal tick is just the shot's own; two or more, the world is frozen.
        bullet.stalled = bullet.stalled.saturating_add(1);
        if bullet.stalled > 1 {
            show_still(batch, bullet);
        }
        return true;
    }
    bullet.clock = clock;
    bullet.stalled = 0;
    bullet.age += 1;
    let mut to: [f64; 3] = std::array::from_fn(|axis| from[axis] + bullet.velocity[axis]);
    let mut wall = false;
    // The block it stopped on.
    let mut struck = None;
    // Each fragile block hit breaks and the path is checked again.
    for attempt in 0..8 {
        let Some(hit) = level.clip(host, from, to, ClipBlock::Collider, ClipFluid::None) else {
            // A stretch outside the loaded world.
            return false;
        };
        if hit.miss {
            break;
        }
        if attempt < 7 && break_if_fragile(
            host,
            level,
            hit.block,
            bullet.gun.heavy,
            &bullet.dimension,
            bullet.owner,
        ) {
            continue;
        }
        to = hit.location;
        struck = Some(hit.block);
        // A forced door gets no bullet hole.
        wall = !(bullet.gun.heavy && {
            // The door gets one push per batch, not one per pellet.
            let column = [hit.block[0], 0, hit.block[2]];
            batch.doors.contains(&column)
                || (impact::force_door(host, level, hit.block, bullet.velocity)
                    && batch.doors.insert(column))
        });
        break;
    }
    // Fragile blocks without collision (torches, for example).
    if distance(from, to) > 0.0001 {
        sweep(
            host,
            level,
            from,
            to,
            bullet.gun.heavy,
            &bullet.dimension,
            bullet.owner,
            &mut batch.swept,
        );
    }
    let low = std::array::from_fn(|axis| from[axis].min(to[axis]) - 1.0);
    let high = std::array::from_fn(|axis| from[axis].max(to[axis]) + 1.0);
    let mut target: Option<(f64, EntityRef, bool)> = None;
    // A little past this tick's end, for a head just beyond it.
    let reach: [f64; 3] = std::array::from_fn(|axis| to[axis] + bullet.velocity[axis] * 0.15);
    let nearby = batch.living(host, level, low, high).to_vec();
    for (entity, corners, uuid) in nearby {
        // The shooter is only ignored as it leaves the muzzle.
        if (bullet.age == 1 && uuid == Some(bullet.owner))
            || (uuid.is_some() && uuid == bullet.passed)
        {
            continue;
        }
        let body = bullets::hit_box(from, to, corners);
        // Heads of long bodies stick out of the body box.
        let wide = [
            corners[0].map(|value| value - 1.2),
            corners[1].map(|value| value + 1.2),
        ];
        if bullets::hit_box(from, to, wide).is_none() {
            continue;
        }
        let head = match uuid {
            Some(uuid) => *batch
                .heads
                .entry(uuid)
                .or_insert_with(|| headshot::head_box(host, entity)),
            None => headshot::head_box(host, entity),
        };
        let on_head = head.and_then(|head| headshot::crosses(from, reach, head));
        // A head outside the body box is a hit on its own, but only within this tick's stretch.
        let head_only = head.and_then(|head| headshot::crosses(from, to, head));
        if let Some(t) = body.or(head_only) {
            if target.is_none_or(|(best, _, _)| t < best) {
                target = Some((t, entity, on_head.is_some()));
            }
        }
    }
    if let Some((t, _, _)) = target {
        to = std::array::from_fn(|axis| from[axis] + (to[axis] - from[axis]) * t);
        wall = false;
    }
    // Target, TNT, bell, block sound and chips; TNT gets no hole.
    let mut stopped = false;
    if let Some(pos) = struck.filter(|_| wall && target.is_none()) {
        // Sound, chips and smoke once per block; the hole is per pellet.
        if batch.struck.insert(pos) {
            stopped = true;
            wall = world::strike(host, level, pos, to, &bullet.dimension);
        }
    }
    let first = bullet.age == 1;
    batch.tracers.push((
        bullet.dimension.clone(),
        Tracer {
            from: if first { bullet.muzzle } else { from },
            to,
            first,
            hit_block: wall,
        },
    ));
    if let Some((_, victim, critical)) = target {
        if shield_stops(host, victim, bullet) {
            send_burst(host, level, "minecraft:crit", to, 0.05, 0.1, 4, 0.0);
            return false;
        }
        let owner = match bullet.mob {
            Some(mob) => host.entity(mob),
            None => host.player(bullet.owner).map(|player| player.entity()),
        };
        let extra = bullet
            .ammo
            .as_deref()
            .map_or(1.0, |ammo| ammo::multiplier(host, ammo, victim));
        let head = if critical { headshot::MULTIPLIER } else { 1.0 };
        let damage =
            bullet.damage * head * (falloff(&bullet.gun, distance(bullet.origin, to)) * extra) as f32;
        if critical {
            headshot::effects(host, level, to);
        }
        // Reset the damage cooldown so every pellet counts. The shooter as direct cause makes knockback (and the
        // shield) work from their position.
        let _ = victim.set_damage_cooldown_time(host, 0);
        // Each death picks one of the messages. If the damage type fails, the arrow one applies.
        let pick = (random() * DAMAGE_TYPES.len() as f64) as usize % DAMAGE_TYPES.len();
        if victim.hurt(host, DAMAGE_TYPES[pick], damage, owner, owner) != Some(true) {
            let _ = victim.hurt(host, "minecraft:arrow", damage, owner, owner);
        }
        if bullet.gun.heavy {
            let away = distance(bullet.origin, to);
            quirks::point_blank(host, victim, bullet.shot, away, bullet.velocity);
        }
        if let (Some(ammo), Some(living)) = (bullet.ammo.as_deref(), host.living(victim)) {
            ammo::affect(host, ammo, victim, living, bullet.shot);
        }
        send_burst(host, level, "minecraft:crit", to, 0.05, 0.1, 4, 0.0);
        // A rifle bullet goes through the first target and keeps half of its damage.
        if bullet.pierce > 0 {
            bullet.pierce -= 1;
            bullet.damage *= 0.5;
            bullet.passed = victim.uuid(host);
            bullet.at = to;
            return true;
        }
        return false;
    }
    if stopped {
        send_burst(host, level, "minecraft:smoke", to, 0.03, 0.01, 3, 0.0);
    }
    if struck.is_some() && target.is_none() && (stopped || wall) {
        return false;
    }
    if !world::water(host, level, bullet, from, to, &mut batch.dry) {
        return false;
    }
    bullet.at = to;
    bullet.velocity[1] -= bullet.gun.gravity;
    bullet.age < bullet.gun.life
}

// Checks the blocks along the path, every SWEEP_STEP, and a little past the end: the block where the
// bullet stopped (glass, Glowstone...) is just beyond the point where it was held.
pub(super) fn sweep(
    host: &mut dyn ServerHost,
    level: LevelRef,
    from: [f64; 3],
    to: [f64; 3],
    heavy: bool,
    dimension: &str,
    shooter: u128,
    swept: &mut BTreeSet<[i32; 3]>,
) {
    let length = distance(from, to);
    let dir = [
        (to[0] - from[0]) / length,
        (to[1] - from[1]) / length,
        (to[2] - from[2]) / length,
    ];
    let mut tested: Option<[i32; 3]> = None;
    let mut along = 0.0;
    loop {
        let reach = f64::min(along, length + 0.3);
        let pos = [
            (from[0] + dir[0] * reach).floor() as i32,
            (from[1] + dir[1] * reach).floor() as i32,
            (from[2] + dir[2] * reach).floor() as i32,
        ];
        if tested != Some(pos) {
            tested = Some(pos);
            if !swept.contains(&pos)
                && !break_if_fragile(host, level, pos, heavy, dimension, shooter)
            {
                swept.insert(pos);
            }
        }
        if along >= length + 0.3 {
            break;
        }
        along += SWEEP_STEP;
    }
}

// Breaks the block if fragile: not air nor a loose plant, low hardness and not in the exception tag.
pub(super) fn break_if_fragile(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    heavy: bool,
    dimension: &str,
    shooter: u128,
) -> bool {
    let Some(state) = level.block_state(host, pos) else {
        return false;
    };
    // Blocks in this tag break whatever their hardness (pointed dripstone: what hangs below falls, as in vanilla).
    let always = level
        .block(host, pos)
        .is_some_and(|key| host.block_in_tag(key, ALWAYS_BREAKS) == Some(true));
    if !always {
        let facts = host.block_states();
        if facts.replaceable(state) != Some(false) {
            return false;
        }
        match facts.destroy_speed(state) {
            Some(hardness) if (0.0..=MAX_HARDNESS).contains(&hardness) => {}
            _ => return false,
        }
    }
    let Some(key) = level.block(host, pos) else {
        return false;
    };
    // Only breaks when sure the block is not in the exception list (if the tag is unavailable, nothing breaks).
    if host.block_in_tag(key, BREAKABLE_EXCEPTIONS) != Some(false) {
        return false;
    }
    if quirks::is_lit_flame(host, level, pos) {
        return false;
    }
    if !heavy && host.block_in_tag(key, HEAVY_ONLY) != Some(false) {
        return false;
    }
    let contents = impact::contents(host, level, pos);
    let _ = level.destroy_block(host, pos, true, None, false);
    impact::release(host, level, pos, contents, dimension, shooter);
    true
}

// Fraction of damage left at this distance (blocks): all up to `falloff_start`, `falloff_min` from
// `falloff_end` on. Between them the loss grows with the square of the distance: it drops slowly at first and faster
// near the end, like the bullet's path.
pub(super) fn falloff(gun: &Gun, blocks: f64) -> f64 {
    if blocks <= gun.falloff_start {
        1.0
    } else if blocks >= gun.falloff_end {
        gun.falloff_min
    } else {
        let t = (blocks - gun.falloff_start) / (gun.falloff_end - gun.falloff_start);
        1.0 - (1.0 - gun.falloff_min) * t * t
    }
}
