// The shot on the server: firing, its sounds and particles, spread and random numbers.
// Linked to: data (gun), flight (bullets), ammo, client (recoil message), mobs, mannequin.

use super::*;

// Maximum bullets per shot, for safety.
pub(super) const MAX_PELLETS: u8 = 32;

// While aiming, pellet spread is this fraction of the normal one.
pub(super) const AIM_SPREAD: f64 = 0.5;

// Distance from the eyes of the shot particles, before the gun's `muzzle`.
pub(super) const MUZZLE: f64 = 0.8;

pub(super) const DEFAULT_FIRE: &str = "scguns:item.blackpowder.fire";

// The shot request reached the server.
pub fn fire(aim: i32, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = cx.player().map_err(|_| "no player".to_string())?;
    let host = cx.server_host().map_err(|_| "no server".to_string())?;
    let aiming = aim != 0;
    if let Some(click) = *CLICK_AT.guard() {
        SERVER_GOT.store(click.elapsed().as_millis() as u64, AtomicOrdering::Relaxed);
    }
    let started = Instant::now();
    let shot = shoot(host, player, aiming);
    SERVER_SPENT.store(started.elapsed().as_millis() as u64, AtomicOrdering::Relaxed);
    // The shot happened: tell the shooter so their client applies camera recoil (and whether aiming).
    if shot {
        if let Some(token) = RECOIL_MSG.guard().as_ref() {
            let _ = token.reply(cx, &VarInt(i32::from(aiming)));
        }
    }
    Ok(())
}

// A player's gun sound for whoever is near: each client plays it in the world, following its maker.
pub(super) fn sound(host: &mut dyn ServerHost, player: PlayerRef, name: &str, volume: f32, pitch: f32) {
    cue(host, player.entity(), name, volume, pitch, effects::HANDLING_RANGE, false);
}

pub(crate) fn cue(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    name: &str,
    volume: f32,
    pitch: f32,
    range: f64,
    heard_by_emitter: bool,
) {
    if let (Some(level), Some(at)) = (entity.level(host), entity.eye_position(host)) {
        let cue = effects::Cue {
            name: name.to_string(),
            emitter: entity.id(),
            volume,
            pitch,
            range,
            heard_by_emitter,
        };
        effects::send_cue(host, level, at, cue);
    }
}

// Shot particle keys. The game only resolves particles at registration, so all a gun
// may use (the KNOWN list) are requested there and kept here.
pub(super) static PARTICLE_KEYS: Mutex<Vec<(&'static str, ParticleKey)>> = Mutex::new(Vec::new());

pub fn register_particles(registrar: &mut dyn Registrar) {
    let mut keys = PARTICLE_KEYS.guard();
    keys.clear();
    for &name in KNOWN {
        keys.push((name, registrar.particle_key(name)));
    }
}

// A particle burst waiting some ticks after the shot (its `delay`), with the point it will come from.
pub(super) struct PendingParticles {
    pub(super) player: u128,
    pub(super) left: i32,
    pub(super) name: String,
    pub(super) at: [f64; 3],
    pub(super) spread: f64,
    pub(super) speed: f64,
    pub(super) count: i32,
    pub(super) ring: f64,
}

pub(super) static PENDING_PARTICLES: Mutex<Vec<PendingParticles>> = Mutex::new(Vec::new());

// Sends a burst to the level with its type's key. A type without a key just drops the burst.
pub(super) fn send_burst(
    host: &mut dyn ServerHost,
    level: LevelRef,
    name: &str,
    at: [f64; 3],
    spread: f64,
    speed: f64,
    count: i32,
    ring: f64,
) {
    let key = PARTICLE_KEYS
        .guard()
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, key)| key.clone());
    let Some(key) = key else {
        return;
    };
    if ring > 0.0 {
        // The client builds the ring: one message instead of one per puff.
        let ring = effects::Ring {
            particle: name.to_string(),
            center: at,
            radius: ring,
            spread,
            count,
        };
        effects::send_ring(host, level, ring);
        return;
    }
    let _ = level.send_particles(
        host,
        &ParticleOptions::simple(key),
        None,
        at,
        [spread; 3],
        speed,
        count,
    );
}

// Releases the shot particles (flash and smoke) in front of the shooter, plus the gun's `muzzle` and each burst's
// `offset`. Those with `delay` wait in the queue. The server sends them to whoever is near.
pub(super) fn spawn_particles(
    host: &mut dyn ServerHost,
    level: LevelRef,
    // The player of the delayed bursts; without one (a mob) all go out at once.
    player: Option<u128>,
    gun: &Gun,
    origin: [f64; 3],
    look: [f64; 3],
) {
    if gun.particles.bursts.is_empty() {
        return;
    }
    let muzzle = muzzle_point(origin, look, gun.particles.muzzle);
    for burst in &gun.particles.bursts {
        let at = muzzle_point(muzzle, look, burst.offset);
        if let Some(player) = player.filter(|_| burst.delay > 0) {
            PENDING_PARTICLES.guard().push(PendingParticles {
                player,
                left: burst.delay,
                name: burst.name.clone(),
                at,
                spread: burst.spread,
                speed: burst.speed,
                count: burst.count,
                ring: burst.ring,
            });
        } else {
            send_burst(
                host, level, &burst.name, at, burst.spread, burst.speed, burst.count, burst.ring,
            );
        }
    }
}

// Tick of the particle queue: sends the bursts whose time came and drops those of players who left.
pub(super) fn tick_pending_particles(host: &mut dyn ServerHost) {
    let mut pending = std::mem::take(&mut *PENDING_PARTICLES.guard());
    if pending.is_empty() {
        return;
    }
    pending.retain_mut(|burst| {
        burst.left -= 1;
        if burst.left > 0 {
            return true;
        }
        if let Some(player) = host.player(burst.player) {
            if let Some(level) = player.level(host) {
                send_burst(
                    host,
                    level,
                    &burst.name,
                    burst.at,
                    burst.spread,
                    burst.speed,
                    burst.count,
                    burst.ring,
                );
            }
        }
        false
    });
    PENDING_PARTICLES.guard().extend(pending);
}

// The server does not trust the client: gun, direction, interval and ammo come from what it sees itself.
pub(super) fn shoot(host: &mut dyn ServerHost, player: PlayerRef, aiming: bool) -> bool {
    let entity = player.entity();
    let Some(living) = host.living(entity) else {
        return false;
    };
    let Some(held) = living.hand_item(host, Hand::Main) else {
        return false;
    };
    let Some(gun) = gun_for(host, &held) else {
        return false;
    };
    if player.has_item_cooldown(host, &gun.id) != Some(false) {
        return false;
    }
    let (Some(eye), Some(look), Some(dimension)) = (
        entity.eye_position(host),
        entity.view_vector(host),
        player.dimension(host),
    ) else {
        return false;
    };

    // Outside Creative the gun needs loaded ammo (the reload key fills it).
    let creative = player.has_infinite_materials(host) == Some(true);
    let rounds = loaded(&held);
    if !creative && rounds < 1 {
        sound(host, player, "minecraft:block.dispenser.fail", 0.6, 1.4);
        return false;
    }

    // Draw time (pistols have none).
    if !quirks::draw_ready(host, player, gun.draw) {
        return false;
    }
    if quirks::wet_powder(host, entity, eye) {
        sound(host, player, "minecraft:block.fire.extinguish", 0.5, 1.8);
        let _ = player.set_item_cooldown(host, &gun.id, gun.rate.max(10));
        return false;
    }
    if gun.heavy {
        quirks::jump_boost(host, entity, look);
    }

    // Bullets leave from the eyes (so a wall against the player stops them), in the view direction, scattered if the
    // gun has spread. Shot damage is split evenly. `pos`, further ahead, is where the particles
    // come from.
    let start = [eye[0], eye[1] - 0.1, eye[2]];
    let pos = [
        start[0] + look[0] * MUZZLE,
        start[1] + look[1] * MUZZLE,
        start[2] + look[2] * MUZZLE,
    ];
    let muzzle = muzzle_point(pos, look, gun.particles.muzzle);
    let dimension = dimension.to_string();
    let pellets = gun.pellets.clamp(1, MAX_PELLETS);
    let damage = gun.damage / f64::from(pellets);
    let spread = if aiming {
        gun.spread * AIM_SPREAD
    } else {
        gun.spread
    };
    let round = ammo::for_shot(host, player, &gun, &held, creative);
    let shot = SHOTS.fetch_add(1, AtomicOrdering::Relaxed);
    for _ in 0..pellets {
        let direction = if spread > 0.0 {
            scatter(look, spread)
        } else {
            look
        };
        BULLETS.guard().push(Bullet {
            owner: player.uuid(),
            mob: None,
            dimension: dimension.clone(),
            gun: gun.clone(),
            origin: start,
            muzzle,
            at: start,
            velocity: direction.map(|value| value * gun.speed),
            age: 0,
            clock: None,
            stalled: 0,
            pierce: gun.pierce,
            passed: None,
            wet: false,
            ammo: round.clone(),
            shot,
            damage: damage as f32,
        });
    }

    // Only after the shot goes out is the loaded round spent and the gun worn. In Creative the wait
    // follows the gun's magazine; otherwise the wait between shots of a magazine is `rate`.
    let wait = if creative {
        next_wait(player.uuid(), &gun)
    } else {
        if let (Some(new), Some(slot)) = (with_loaded(&held, rounds - 1, None), player.selected_slot(host)) {
            let _ = player.set_inventory_slot(host, slot as u32, Some(new));
        }
        gun.rate
    };
    let _ = living.hurt_and_break(host, EquipmentSlot::MainHand, gun.wear);
    let _ = player.set_item_cooldown(host, &gun.id, wait);
    // The shooter already heard it on the click.
    let (name, volume) = (gun.sounds.fire(), gun.sounds.fire_volume());
    cue(host, player.entity(), name, volume, 1.0, effects::SHOT_RANGE, true);
    queue_shot_sounds(player.uuid(), &gun);
    // The first stretch happens now, without waiting for the end of the tick.
    let (mut mine, others): (Vec<Bullet>, Vec<Bullet>) = std::mem::take(&mut *BULLETS.guard())
        .into_iter()
        .partition(|bullet| bullet.shot == shot);
    let mut batch = Batch::default();
    mine.retain_mut(|bullet| fly(host, bullet, &mut batch));
    batch.send(host);
    BULLETS.guard().extend(others.into_iter().chain(mine));
    if let Some(level) = player.level(host) {
        spawn_particles(host, level, Some(player.uuid()), &gun, pos, look);
        world::noise(host, level, player);
    }
    true
}

pub(super) fn scatter(look: [f64; 3], degrees: f64) -> [f64; 3] {
    let helper = if look[1].abs() < 0.99 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let right = normalize(cross(look, helper));
    let up = cross(right, look);
    // The square root spreads points evenly over the cone's disk, not only near the center.
    let tilt = random().sqrt() * degrees.to_radians();
    let turn = random() * std::f64::consts::TAU;
    let (along_right, along_up) = (tilt.tan() * turn.cos(), tilt.tan() * turn.sin());
    normalize([
        look[0] + right[0] * along_right + up[0] * along_up,
        look[1] + right[1] * along_right + up[1] * along_up,
        look[2] + right[2] * along_right + up[2] * along_up,
    ])
}

// A number between 0 and 1 (xorshift), seeded by the clock on first use. Only spread uses it, and needs no
// more than that.
pub(super) static RANDOM: Mutex<u64> = Mutex::new(0);

pub fn random() -> f64 {
    let mut state = RANDOM.guard();
    if *state == 0 {
        *state = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|time| time.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15)
            | 1;
    }
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
}

// A sound played shortly after the shot (the gun's `shot` sounds), waiting in the queue.
pub(super) struct PendingSound {
    pub(super) player: u128,
    pub(super) left: i32,
    pub(super) name: String,
    pub(super) volume: f32,
    pub(super) pitch: f32,
}

pub(super) static PENDING_SOUNDS: Mutex<Vec<PendingSound>> = Mutex::new(Vec::new());

// Queues the after-shot sounds, each with its remaining ticks.
pub(super) fn queue_shot_sounds(player: u128, gun: &Gun) {
    if gun.sounds.shot.is_empty() {
        return;
    }
    PENDING_SOUNDS
        .guard()
        .extend(gun.sounds.shot.iter().map(|cue| PendingSound {
            player,
            left: cue.at,
            name: cue.name.clone(),
            volume: cue.volume,
            pitch: cue.pitch,
        }));
}

// Tick of the queue: plays what is due and drops those of players who left.
pub(super) fn tick_shot_sounds(host: &mut dyn ServerHost) {
    let mut pending = std::mem::take(&mut *PENDING_SOUNDS.guard());
    if pending.is_empty() {
        return;
    }
    pending.retain_mut(|sound_left| {
        sound_left.left -= 1;
        if sound_left.left > 0 {
            return true;
        }
        if let Some(player) = host.player(sound_left.player) {
            sound(
                host,
                player,
                &sound_left.name,
                sound_left.volume,
                sound_left.pitch,
            );
        }
        false
    });
    PENDING_SOUNDS.guard().extend(pending);
}

pub(super) static SHOTS: AtomicU64 = AtomicU64::new(0);
