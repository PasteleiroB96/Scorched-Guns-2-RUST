// Root of the guns: the submodules, the messages between client and server, the server tick and the world reset.
// The work is in: data (loading), client, firing, flight and magazine. Linked to: lib (hooks).

mod ammo;
mod client;
mod data;
mod flight;
mod magazine;
mod seen;
mod firing;
mod impact;
pub mod headshot;
pub mod hud;
pub mod mannequin;
mod quirks;
pub mod mobs;
pub mod tooltip;
mod world;

use crate::animation;
use crate::effects;
use crate::gun_types;
use crate::bullets::{self, Tracer};
use mod_api::serde_json::{self, Value};
use mod_api::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, AtomicBool, AtomicU32, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;
use crate::locks::{MutexExt, RwLockExt};
use crate::particles::{muzzle_point, GunParticles, KNOWN};
use crate::sounds::{due, GunSounds};
use crate::math::{cross, distance, normalize};
use self::seen::Seen;

use self::client::{CLIENT_ITEMS, held_gun, USE_HELD, USE_PRESSED, USE_REPLAY, AIM_DELAY, aiming, track_use, Recoil, RECOIL, RECOIL_CLIMB, RECOIL_HOLD, RECOIL_SNAP, RECOIL_RECOVER, AIM_RECOIL, PENDING_RELOAD, start_reload_clip, LAST_HELD, track_held, PENDING_SHOT, CLICK_AT, SERVER_GOT, SERVER_SPENT, TIMING, PREDICTED, PREDICT_FOR, NEXT_SHOT, predict, predict_tick, start_recoil, SHOT_WINDOW, OWN_EYE, SHOT_WINDOW_TICKS, OWN_FLASH_RANGE, track_eye, apply_recoil, view_bob, BOB_LIMIT, MAIN_SWING, OFF_SWING, goes_in_support_hand, clear_client};
pub use self::client::{forget_client_items, gun_id, holds_gun, is_aiming, compute_fov_modifier, reloading, recoiled, DELAY_METER, particle_added, render_hand, attack_key, client_tick};
use self::data::{Gun, DEFAULT_AMMO, GUNS, read_gun, Listener, ITEMS, gun_for, loaded, with_loaded};
pub use self::data::{register};
use self::flight::{MAX_HARDNESS, BREAKABLE_EXCEPTIONS, DAMAGE_TYPES, ALWAYS_BREAKS, HEAVY_ONLY, SWEEP_STEP, Bullet, BULLETS, SHIELDED, SHIELD_COOLDOWN, shield_stops, show_still, Near, Batch, fly, sweep, break_if_fragile, falloff};
use self::magazine::{Reload, RELOADS, MOD_ID, RELOAD_KEY, MAGAZINES, next_wait, start_reload, tick_reloads, play_reload_cues, reload_step, finish_reload};
pub use self::magazine::{reload};
use self::firing::{MAX_PELLETS, AIM_SPREAD, MUZZLE, DEFAULT_FIRE, sound, PARTICLE_KEYS, PendingParticles, PENDING_PARTICLES, send_burst, spawn_particles, tick_pending_particles, shoot, scatter, RANDOM, PendingSound, PENDING_SOUNDS, queue_shot_sounds, tick_shot_sounds, SHOTS};
pub use self::firing::{fire, register_particles, random};
pub(crate) use self::firing::{cue};

// The "shoot" message, client to server. Its number says whether the player was aiming (1) or not (0).
static FIRE: Mutex<Option<ToServer<VarInt>>> = Mutex::new(None);

// The "reload" message, client to server.
static RELOAD: Mutex<Option<ToServer<VarInt>>> = Mutex::new(None);

pub fn keep(fire: ToServer<VarInt>) {
    *FIRE.guard() = Some(fire);
}

// The "recoil" message, server to client: 1 if the player was aiming, 0 if not.
static RECOIL_MSG: Mutex<Option<ToClient<VarInt>>> = Mutex::new(None);

pub fn keep_recoil(recoil: ToClient<VarInt>) {
    *RECOIL_MSG.guard() = Some(recoil);
}

// The "reload started" message, server to client: the reload length in ticks.
static RELOAD_MSG: Mutex<Option<ToClient<VarInt>>> = Mutex::new(None);

pub fn keep_reload_start(message: ToClient<VarInt>) {
    *RELOAD_MSG.guard() = Some(message);
}

pub fn keep_reload(reload: ToServer<VarInt>) {
    *RELOAD.guard() = Some(reload);
}

// Server state that belongs to one world: cleared when the server starts and stops, so nothing is carried
// to the next world. The loaded gun and ammo files stay.
pub fn clear_world() {
    BULLETS.guard().clear();
    RELOADS.guard().clear();
    MAGAZINES.guard().clear();
    SHIELDED.clear();
    PENDING_PARTICLES.guard().clear();
    PENDING_SOUNDS.guard().clear();
    ITEMS.guard().clear();
    mobs::clear();
    mannequin::clear();
    world::clear();
    quirks::clear();
    ammo::clear();
    headshot::clear();
}

// Server tick: each bullet flies its stretch.
pub fn server_tick(host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
    if !matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
        return;
    }
    tick_reloads(host);
    tick_shot_sounds(host);
    tick_pending_particles(host);
    mobs::tick(host);
    mannequin::tick(host);
    world::tick(host);
    let mut bullets = std::mem::take(&mut *BULLETS.guard());
    if bullets.is_empty() {
        return;
    }
    let mut batch = Batch::default();
    bullets.retain_mut(|bullet| fly(host, bullet, &mut batch));
    batch.send(host);
    BULLETS.guard().extend(bullets);
}
