// Client side of the guns: which item is a gun, use and aim controls, shot prediction, camera recoil and the hand
// drawing. Linked to: animation, hud, effects, bullets, firing (server), lib (hooks).

use super::*;

// Client items already resolved (item key and gun id), so the lookup is not redone on every frame.
// Emptied when the animation files reload and when the world closes.
pub(super) static CLIENT_ITEMS: Mutex<Vec<(ItemKey, String)>> = Mutex::new(Vec::new());

pub fn forget_client_items() {
    CLIENT_ITEMS.guard().clear();
}

// Gun id of an item (client): one of the guns the animations know.
pub fn gun_id(host: &dyn Host, stack: &ItemStack) -> Option<String> {
    let mut items = CLIENT_ITEMS.guard();
    if items.is_empty() {
        *items = animation::gun_ids()
            .into_iter()
            .filter_map(|id| {
                let key = Identifier::parse(&id).ok().and_then(|name| host.item_key(&name))?;
                Some((key, id))
            })
            .collect();
    }
    items
        .iter()
        .find(|(item, _)| *item == stack.item())
        .map(|(_, id)| id.clone())
}

// Id of the gun the player holds in the main hand (client), if it is a known one.
// For feel.rs.
pub fn holds_gun(host: &dyn ClientHost) -> bool {
    held_gun(host).is_some()
}

pub fn is_aiming(host: &dyn ClientHost) -> bool {
    aiming(host).is_some()
}

pub(super) fn held_gun(host: &dyn ClientHost) -> Option<String> {
    let held = host
        .local_player()
        .and_then(|player| host.living(player.entity()))
        .and_then(|living| living.hand_item(host, Hand::Main))?;
    gun_id(host, &held)
}

// Ticks in a row the use (right) button has been held with one of our guns in the main hand.
pub(super) static USE_HELD: AtomicU32 = AtomicU32::new(0);

// Whether the use button was clicked with the gun in hand since the last tick (the click was cancelled in the hook).
pub(super) static USE_PRESSED: AtomicBool = AtomicBool::new(false);

// Ticks left in which a replayed click passes the hook without being cancelled.
pub(super) static USE_REPLAY: AtomicU32 = AtomicU32::new(0);

// Ticks the button must be held to count as aiming: a shorter click is just a click and works
// as usual (open a door, place a block, use the off hand item).
pub(super) const AIM_DELAY: u32 = 3;

// Whether the player is aiming: use (right) button held for AIM_DELAY ticks, no screen open, with one of
// our guns in the main hand. Returns the gun id.
pub(super) fn aiming(host: &dyn ClientHost) -> Option<String> {
    if !host.playing() || USE_HELD.load(AtomicOrdering::Relaxed) < AIM_DELAY {
        return None;
    }
    let down = matches!(host.mapping("key.use"), Ok(Some(mapping)) if mapping.down);
    if !down {
        return None;
    }
    held_gun(host)
}

// Every tick: counts how long right click has been held with the gun. The hook cancels every use with
// the gun in hand (aiming uses nothing), so a quick click, released before it becomes aiming, is replayed here to
// work normally.
pub(super) fn track_use(host: &mut dyn ClientHost) {
    let replay = USE_REPLAY.load(AtomicOrdering::Relaxed);
    if replay > 0 {
        USE_REPLAY.store(replay - 1, AtomicOrdering::Relaxed);
    }
    let using = host.playing()
        && matches!(host.mapping("key.use"), Ok(Some(mapping)) if mapping.down)
        && held_gun(host).is_some();
    if using {
        USE_HELD.fetch_add(1, AtomicOrdering::Relaxed);
        return;
    }
    let held = USE_HELD.swap(0, AtomicOrdering::Relaxed);
    let pressed = USE_PRESSED.swap(false, AtomicOrdering::Relaxed);
    if (held > 0 || pressed) && held < AIM_DELAY && held_gun(host).is_some() {
        USE_REPLAY.store(3, AtomicOrdering::Relaxed);
        let _ = host.click_mapping("key.use");
    }
}

// Field of view while aiming: narrows by the gun's amount. The game already smooths going in and out of aim.
pub fn compute_fov_modifier(host: &dyn ClientHost, event: &mut ComputeFovModifierEvent<'_>) {
    if let Some(gun) = aiming(host) {
        event.modifier *= animation::zoom(&gun);
    }
}

// Camera recoil, client side: degrees still to rise, to turn sideways and to come back.
pub(super) struct Recoil {
    pub(super) rise: f32,
    pub(super) side: f32,
    pub(super) recover: f32,
    // Ticks the camera stays up before it starts to come down.
    pub(super) hold: u32,
}

pub(super) static RECOIL: Mutex<Recoil> = Mutex::new(Recoil {
    rise: 0.0,
    side: 0.0,
    recover: 0.0,
    hold: 0,
});

// Fraction of the remaining rise (and turn) the camera covers each tick.
pub(super) const RECOIL_CLIMB: f32 = 0.75;

// Time (ticks) the camera stays at the top of the recoil before coming down. Each new shot restarts
// the wait, so a burst keeps climbing.
pub(super) const RECOIL_HOLD: u32 = 2;

// When fewer degrees than this remain to go up (or down), the camera finishes at once, without the
// slow tail.
pub(super) const RECOIL_SNAP: f32 = 0.25;

// Fraction of the rise that comes back by itself after the shot (the rest stays: a burst drifts the aim up).
pub(super) const RECOIL_RECOVER: f32 = 0.5;

// While aiming, recoil is this fraction of the normal one.
pub(super) const AIM_RECOIL: f32 = 0.5;

// The server reported that a reload started (and how many ticks it takes). The client plays the reload clip of the
// gun held, with that length.
pub(super) static PENDING_RELOAD: Mutex<Option<i32>> = Mutex::new(None);

pub fn reloading(ticks: i32) -> Result<(), String> {
    *PENDING_RELOAD.guard() = Some(ticks);
    Ok(())
}

pub(super) fn start_reload_clip(host: &dyn ClientHost) {
    let Some(ticks) = PENDING_RELOAD.guard().take() else {
        return;
    };
    if let Some(gun) = held_gun(host) {
        animation::play_clip(&gun, "reload", Some(ticks as f32));
    }
}

// Gun held on the previous tick: switching to one of our guns plays the draw clip.
pub(super) static LAST_HELD: Mutex<Option<String>> = Mutex::new(None);

pub(super) fn track_held(host: &dyn ClientHost) {
    let now = held_gun(host);
    let mut last = LAST_HELD.guard();
    if *last != now {
        if let Some(gun) = &now {
            animation::play_clip(gun, "draw", None);
        }
        *last = now;
    }
}

// The server reported the shot happened (and whether the player aimed). The client applies recoil next tick with the
// gun held: so recoil and gun numbers come from the client's own animation files.
pub(super) static PENDING_SHOT: Mutex<Option<bool>> = Mutex::new(None);

pub fn recoiled(value: i32) -> Result<(), String> {
    if let Some(click) = *CLICK_AT.guard() {
        let answer = click.elapsed().as_millis() as u64;
        *TIMING.guard() = Some((SERVER_GOT.load(AtomicOrdering::Relaxed), answer));
    }
    // This shot already had its kick and sound on the click.
    let left = PREDICTED.load(AtomicOrdering::Relaxed);
    if left > 0 {
        PREDICTED.store(left - 1, AtomicOrdering::Relaxed);
    } else {
        *PENDING_SHOT.guard() = Some(value & 1 != 0);
        UNHEARD_SHOT.store(true, AtomicOrdering::Relaxed);
    }
    Ok(())
}

// Delay meter (mod setting, off by default): when the click happened, how long the request took to reach the server
// (singleplayer only, where both are in one process) and what to show on screen.
pub const DELAY_METER: &str = "delay_meter";

pub(super) static CLICK_AT: Mutex<Option<Instant>> = Mutex::new(None);

pub(super) static SERVER_GOT: AtomicU64 = AtomicU64::new(0);

pub(super) static SERVER_SPENT: AtomicU64 = AtomicU64::new(0);

pub(super) static TIMING: Mutex<Option<(u64, u64)>> = Mutex::new(None);

// Shots the client already showed that the server has not confirmed, ticks until giving up on them and until the next.
pub(super) static PREDICTED: AtomicU32 = AtomicU32::new(0);

pub(super) static PREDICT_FOR: AtomicU32 = AtomicU32::new(0);

pub(super) static NEXT_SHOT: AtomicU32 = AtomicU32::new(0);

// Shows kick, flash and sound at the click, without waiting for the server, when the shot should happen.
// Set when the server confirms a shot this client did not predict, so its sound is still missing.
static UNHEARD_SHOT: AtomicBool = AtomicBool::new(false);

// Plays the shooter's own shot sound and returns the gun's wait between shots.
fn play_own_shot(host: &mut dyn ClientHost, player: PlayerRef, gun: &str) -> u32 {
    // In singleplayer the gun data is at hand; on a server, the default applies.
    let data = GUNS.read_guard().get(gun).cloned();
    let (sound_name, wait) = data.map_or((DEFAULT_FIRE.to_string(), 6), |data| {
        (data.sounds.fire().to_string(), data.rate.max(1) as u32)
    });
    let own = effects::Cue {
        name: sound_name,
        emitter: player.entity().id(),
        volume: 1.0,
        pitch: 1.0,
        range: effects::SHOT_RANGE,
        heard_by_emitter: false,
    };
    effects::play(host, &own);
    wait
}

// The server skips the shooter when it sends the shot sound, so an unpredicted shot plays it here.
fn play_unheard_shot(host: &mut dyn ClientHost) {
    if !UNHEARD_SHOT.swap(false, AtomicOrdering::Relaxed) {
        return;
    }
    if let (Some(player), Some(gun)) = (host.local_player(), held_gun(host)) {
        play_own_shot(host, player, &gun);
    }
}

pub(super) fn predict(host: &mut dyn ClientHost, aiming: bool) {
    if NEXT_SHOT.load(AtomicOrdering::Relaxed) > 0 {
        return;
    }
    let Some(player) = host.local_player() else {
        return;
    };
    // The game's own cooldown of the held item: nothing is shown while it runs.
    if host.local_held_cooldown_percent(Hand::Main).is_some_and(|left| left > 0.0) {
        return;
    }
    // Wet gun or still being drawn: no prediction.
    if player.entity().is_under_water(host) == Some(true) || !hud::drawn() {
        return;
    }
    let Some(held) = host
        .living(player.entity())
        .and_then(|living| living.hand_item(host, Hand::Main))
    else {
        return;
    };
    if loaded(&held) < 1 && player.has_infinite_materials(host) != Some(true) {
        return;
    }
    let Some(name) = held_gun(host) else {
        return;
    };
    let wait = play_own_shot(host, player, &name);
    *PENDING_SHOT.guard() = Some(aiming);
    start_recoil(host);
    PREDICTED.fetch_add(1, AtomicOrdering::Relaxed);
    PREDICT_FOR.store(20, AtomicOrdering::Relaxed);
    NEXT_SHOT.store(wait, AtomicOrdering::Relaxed);
}

pub(super) fn predict_tick(host: &mut dyn ClientHost) {
    let wait = NEXT_SHOT.load(AtomicOrdering::Relaxed);
    NEXT_SHOT.store(wait.saturating_sub(1), AtomicOrdering::Relaxed);
    let left = PREDICT_FOR.load(AtomicOrdering::Relaxed);
    PREDICT_FOR.store(left.saturating_sub(1), AtomicOrdering::Relaxed);
    // A predicted shot the server refused must not silence the next one.
    if left == 0 {
        PREDICTED.store(0, AtomicOrdering::Relaxed);
    }
    let shown = TIMING.guard().take();
    if let Some((got, answer)) = shown.filter(|_| host.setting_bool(DELAY_METER) == Some(true)) {
        let spent = SERVER_SPENT.load(AtomicOrdering::Relaxed);
        let line = format!("Shot: received in {got} ms, computed in {spent} ms, reply in {answer} ms");
        let _ = host.show_action_bar(Text::literal(line));
    }
}

// Adds the gun's recoil to what is still to be applied and starts its kick in hand.
pub(super) fn start_recoil(host: &dyn ClientHost) {
    let Some(aiming) = PENDING_SHOT.guard().take() else {
        return;
    };
    let Some(gun) = held_gun(host) else {
        return;
    };
    let (up, side) = animation::camera_kick(&gun);
    let mut scale = if aiming { AIM_RECOIL } else { 1.0 };
    // Crouching and standing still steadies a rifle.
    let still = host.local_player().is_some_and(|player| {
        let entity = player.entity();
        entity.is_shift_key_down(host) == Some(true)
            && entity
                .velocity(host)
                .is_some_and(|velocity| velocity[0].hypot(velocity[2]) < 0.02)
    });
    if still {
        scale *= hud::steady();
    }
    let drift = (random() as f32 * 2.0 - 1.0) * side * scale;
    let mut recoil = RECOIL.guard();
    recoil.rise += up * scale;
    recoil.recover += up * scale * RECOIL_RECOVER;
    recoil.side += drift;
    recoil.hold = RECOIL_HOLD;
    animation::play_shot(&gun, scale, aiming);
    animation::flash(&gun, random() as f32, random() < 0.5);
}

// To hide the shooter's own flash particle in first person (they see the flash drawn on the gun):
// ticks since the last click it may still arrive, and the shooter's eyes when the camera is theirs.
pub(super) static SHOT_WINDOW: AtomicU32 = AtomicU32::new(0);

pub(super) static OWN_EYE: Mutex<Option<[f64; 3]>> = Mutex::new(None);

pub(super) const SHOT_WINDOW_TICKS: u32 = 20;

// The flash particle spawns closer than this to the shooter's eyes.
pub(super) const OWN_FLASH_RANGE: f64 = 3.0;

pub(super) fn track_eye(host: &dyn ClientHost) {
    let left = SHOT_WINDOW.load(AtomicOrdering::Relaxed);
    SHOT_WINDOW.store(left.saturating_sub(1), AtomicOrdering::Relaxed);
    let eye = if host.camera_type().is_first_person() {
        host.camera().map(|camera| camera.position)
    } else {
        None
    };
    *OWN_EYE.guard() = eye;
}

pub fn particle_added(event: &mut ClientParticleAddedEvent<'_>) -> Flow {
    if SHOT_WINDOW.load(AtomicOrdering::Relaxed) == 0 {
        return Flow::Continue;
    }
    let is_flash = PARTICLE_KEYS
        .guard()
        .iter()
        .any(|(name, key)| *name == "scguns:muzzle_flash" && *key == event.options.ty);
    if !is_flash {
        return Flow::Continue;
    }
    let near = OWN_EYE
        .guard()
        .is_some_and(|eye| distance(eye, event.position) < OWN_FLASH_RANGE);
    let drawn = LAST_HELD.guard().as_deref().is_some_and(animation::draws_flash);
    if near && drawn {
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

// One recoil step per tick: the camera rises (RECOIL_CLIMB of the rest each tick, the end at once), stays up
// for RECOIL_HOLD ticks and only then part returns (a quarter of the rest per tick). It turns sideways the same way
// it rises. In Minecraft a negative vertical angle is looking up.
pub(super) fn apply_recoil(host: &mut dyn ClientHost) {
    let (pitch_by, yaw_by) = {
        let mut recoil = RECOIL.guard();
        let mut pitch = 0.0_f32;
        if recoil.rise > RECOIL_SNAP {
            let step = recoil.rise * RECOIL_CLIMB;
            recoil.rise -= step;
            pitch -= step;
        } else if recoil.rise > 0.0 {
            pitch -= recoil.rise;
            recoil.rise = 0.0;
        } else if recoil.hold > 0 {
            recoil.hold -= 1;
        } else if recoil.recover > RECOIL_SNAP {
            let step = recoil.recover * 0.25;
            recoil.recover -= step;
            pitch += step;
        } else {
            pitch += recoil.recover;
            recoil.recover = 0.0;
        }
        let yaw = if recoil.side.abs() > 0.01 {
            let step = recoil.side * RECOIL_CLIMB;
            recoil.side -= step;
            step
        } else {
            recoil.side = 0.0;
            0.0
        };
        (pitch, yaw)
    };
    if pitch_by == 0.0 && yaw_by == 0.0 {
        return;
    }
    // The current angle comes from the game camera (the client cannot read the player's rotation otherwise).
    let Some(camera) = host.camera() else {
        return;
    };
    // In the front camera the camera looks opposite to the player: undo that before applying.
    let (yaw, pitch) = if host.camera_type().is_mirrored() {
        (camera.yaw - 180.0, -camera.pitch)
    } else {
        (camera.yaw, camera.pitch)
    };
    let _ = host.set_local_rotation(yaw + yaw_by, pitch + pitch_by);
}

// The walking view bob, in blocks (right, up). The game multiplies it into the projection, and its translation
// is in the last column of the matrix (divided by each axis scale). Without bob the column is zero.
pub(super) fn view_bob(host: &dyn ClientHost) -> [f32; 2] {
    let Some(camera) = host.camera() else {
        return [0.0, 0.0];
    };
    let (px, py) = (camera.projection[0], camera.projection[5]);
    if px.abs() < 1e-4 || py.abs() < 1e-4 {
        return [0.0, 0.0];
    }
    [
        (camera.projection[12] / px).clamp(-BOB_LIMIT, BOB_LIMIT),
        (camera.projection[13] / py).clamp(-BOB_LIMIT, BOB_LIMIT),
    ]
}

// The largest bob accepted (blocks): a bigger value is not walking bob.
pub(super) const BOB_LIMIT: f32 = 0.25;

// Swing progress of each hand in the last frame (f32 bits).
pub(super) static MAIN_SWING: AtomicU32 = AtomicU32::new(0);

pub(super) static OFF_SWING: AtomicU32 = AtomicU32::new(0);

// Whether this off hand item is shown in the support hand of the gun: two handed guns (the short ones point with one
// arm), with a model and arms to draw. Shields stay as the game draws them.
pub(super) fn goes_in_support_hand(host: &dyn ClientHost, gun: &str, stack: &ItemStack) -> bool {
    let shield = Identifier::parse("minecraft:shield")
        .ok()
        .and_then(|id| host.item_key(&id));
    animation::has_model(gun)
        && !animation::points_arm(gun)
        && host.local_player_arm_skin().is_some()
        && shield != Some(stack.item())
}

// The gun in the main hand, first person, every frame: if it is one of ours, the animation engine
// adds aim and kick to the hand pose.
pub fn render_hand(host: &dyn ClientHost, event: &mut RenderHandEvent<'_, '_>) -> Flow {
    if matches!(event.render.hand, Hand::Off) {
        // Off hand: if the main one holds one of our guns, its item sinks while aiming.
        OFF_SWING.store(event.render.swing.to_bits(), AtomicOrdering::Relaxed);
        if let Some(gun) = held_gun(host) {
            // With a two handed gun the item is drawn in the gun's support hand (below), not on the screen.
            let carried = event.render.stack;
            if carried.is_some_and(|stack| goes_in_support_hand(host, &gun, stack)) {
                return Flow::Cancel;
            }
            animation::offhand(&gun, &mut event.render.translation);
            // One handed gun: the free hand's item is what reaches out on an interaction.
            let swing = f32::from_bits(MAIN_SWING.load(AtomicOrdering::Relaxed));
            let reach = (swing.clamp(0.0, 1.0) * std::f32::consts::PI).sin();
            event.render.translation[1] += 0.1 * reach;
            event.render.translation[2] -= 0.15 * reach;
        }
        return Flow::Continue;
    }
    if !matches!(event.render.hand, Hand::Main) {
        return Flow::Continue;
    }
    let Some(stack) = event.render.stack else {
        return Flow::Continue;
    };
    let Some(gun) = gun_id(host, stack) else {
        return Flow::Continue;
    };
    // The gun hand never swings (attacks are cancelled): any swing here is an interaction, done by the other hand.
    MAIN_SWING.store(event.render.swing.to_bits(), AtomicOrdering::Relaxed);
    let off_swing = f32::from_bits(OFF_SWING.load(AtomicOrdering::Relaxed));
    let carried = host
        .local_player()
        .and_then(|player| host.living(player.entity()))
        .and_then(|living| living.hand_item(host, Hand::Off))
        .filter(|stack| goes_in_support_hand(host, &gun, stack));
    let other_hand = animation::OtherHand {
        item: carried.as_ref(),
        swing: event.render.swing.max(off_swing),
    };
    let is_aiming = aiming(host).is_some();
    let left_handed = host.gui_options().main_hand_left;
    let partial = event.render.partial;
    if animation::has_model(&gun) {
        // The gun has its own model: draw the hand with boxes instead of the game's drawing. If nothing is drawn
        // (texture not found, for example), the game draws as usual.
        let mut translation = [0.0_f32; 3];
        let mut rotation = [0.0_f32; 3];
        animation::apply(
            &gun,
            is_aiming,
            left_handed,
            view_bob(host),
            partial,
            &mut translation,
            &mut rotation,
        );
        let hold = animation::hold(&gun, left_handed);
        for axis in 0..3 {
            translation[axis] += hold[axis];
        }
        let side = if left_handed { -1.0 } else { 1.0 };
        let equip = event.render.equip;
        if animation::draw_model(
            &mut *event.draw,
            &gun,
            translation,
            rotation,
            side,
            equip,
            partial,
            host.local_player_arm_skin(),
            other_hand,
        ) {
            return Flow::Cancel;
        }
    }
    animation::apply(
        &gun,
        is_aiming,
        left_handed,
        view_bob(host),
        partial,
        &mut event.render.translation,
        &mut event.render.rotation,
    );
    Flow::Continue
}

// Left click on the client. With a gun in the main hand it never attacks or breaks blocks: it is cancelled, and
// a new click (not a held key) asks the server for the shot.
pub fn attack_key(
    host: &mut dyn ClientHost,
    event: &mut InteractionKeyMappingTriggeredEvent,
) -> Flow {
    if event.key == InteractionKey::Use {
        // With a gun in the main hand right click aims (held) and uses nothing: without this, aiming repeated the use
        // every 4 ticks (placing torches, opening doors...). A quick click is replayed in client_tick and passes here.
        if held_gun(host).is_none() || USE_REPLAY.load(AtomicOrdering::Relaxed) > 0 {
            return Flow::Continue;
        }
        if event.attempt == InteractionAttempt::Press {
            USE_PRESSED.store(true, AtomicOrdering::Relaxed);
        }
        event.swing_hand = false;
        return Flow::Cancel;
    }
    if event.key != InteractionKey::Attack || event.hand != Hand::Main {
        return Flow::Continue;
    }
    if held_gun(host).is_none() {
        return Flow::Continue;
    }
    if event.attempt == InteractionAttempt::Press {
        SHOT_WINDOW.store(SHOT_WINDOW_TICKS, AtomicOrdering::Relaxed);
        let aim = i32::from(aiming(host).is_some());
        *CLICK_AT.guard() = Some(Instant::now());
        if let Some(token) = FIRE.guard().as_ref() {
            let _ = token.send(host, &VarInt(aim));
        }
        predict(host, aim != 0);
    }
    // Cancelling the click does not stop the arm swing: without this the game's swing lifts the gun on each shot
    // and mixes with the kick (and other players see the arm hitting).
    event.swing_hand = false;
    Flow::Cancel
}

// Reload key, checked every client tick. The key press is always consumed (with no screen
// open), and only becomes a server request with one of our guns in hand.
pub fn client_tick(host: &mut dyn ClientHost) {
    if host.local_player().is_none() {
        clear_client();
        return;
    }
    animation::tick();
    track_eye(host);
    bullets::client_tick(host);
    effects::client_tick(host, |name| {
        PARTICLE_KEYS
            .guard()
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, key)| *key)
    });
    predict_tick(host);
    play_unheard_shot(host);
    track_use(host);
    track_held(host);
    start_reload_clip(host);
    hud::client_tick(host);
    start_recoil(host);
    apply_recoil(host);
    if host.consume_click(MOD_ID, RELOAD_KEY) && held_gun(host).is_some() {
        if let Some(token) = RELOAD.guard().as_ref() {
            let _ = token.send(host, &VarInt(0));
        }
    }
}

// Client side of the same, while there is no local player.
pub(super) fn clear_client() {
    *RECOIL.guard() = Recoil {
        rise: 0.0,
        side: 0.0,
        recover: 0.0,
        hold: 0,
    };
    *PENDING_RELOAD.guard() = None;
    *PENDING_SHOT.guard() = None;
    UNHEARD_SHOT.store(false, AtomicOrdering::Relaxed);
    *LAST_HELD.guard() = None;
    PREDICTED.store(0, AtomicOrdering::Relaxed);
    NEXT_SHOT.store(0, AtomicOrdering::Relaxed);
    forget_client_items();
    hud::clear();
    bullets::clear();
    effects::clear();
    animation::stop_all();
}
