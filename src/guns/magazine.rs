// Reloading on the server: magazines, the running reloads and their sound cues.
// Linked to: data (gun), ammo, client (reload clip), firing (wait between shots).

use super::*;

// A reload in progress: valid while the player holds the same gun in the same slot.
pub(super) struct Reload {
    pub(super) player: u128,
    pub(super) gun: Arc<Gun>,
    pub(super) slot: usize,
    pub(super) left: i32,
}

pub(super) static RELOADS: Mutex<Vec<Reload>> = Mutex::new(Vec::new());

pub(super) const MOD_ID: &str = "scguns";

// Id of the reload key (registered in lib.rs).
pub(super) const RELOAD_KEY: &str = "reload";

// How many shots of each magazine each player has fired with each gun. The server only needs this for guns
// with more than one shot (the Doublet): the last of the magazine waits the whole reload.
pub(super) static MAGAZINES: Mutex<BTreeMap<(u128, String), u8>> = Mutex::new(BTreeMap::new());

// Time until the next shot, in ticks. Single shot guns must reload after each shot, so they wait the
// whole reload (the original's `rate` of 6 ticks only applies between shots of one magazine).
pub(super) fn next_wait(player: u128, gun: &Gun) -> i32 {
    if gun.magazine <= 1 {
        return gun.reload;
    }
    let mut fired = MAGAZINES.guard();
    let count = fired.entry((player, gun.id.clone())).or_insert(0);
    *count += 1;
    if *count >= gun.magazine {
        *count = 0;
        gun.reload
    } else {
        gun.rate
    }
}

// The reload request reached the server.
pub fn reload(cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = cx.player().map_err(|_| "no player".to_string())?;
    let host = cx.server_host().map_err(|_| "no server".to_string())?;
    let started = start_reload(host, player);
    // The reload started: tell the player (and how long) so the client plays the animation.
    if let Some(ticks) = started {
        if let Some(token) = RELOAD_MSG.guard().as_ref() {
            let _ = token.reply(cx, &VarInt(ticks));
        }
    }
    Ok(())
}

// Starts the reload if the gun in hand has room, there is ammo in the inventory and the gun is not waiting. The
// item cooldown (and its bar) lasts the whole reload, which also blocks firing meanwhile.
pub(super) fn start_reload(host: &mut dyn ServerHost, player: PlayerRef) -> Option<i32> {
    let Some(living) = host.living(player.entity()) else {
        return None;
    };
    let Some(held) = living.hand_item(host, Hand::Main) else {
        return None;
    };
    let Some(gun) = gun_for(host, &held) else {
        return None;
    };
    // No reload in Creative, and a full gun does not reload.
    if player.has_infinite_materials(host) == Some(true)
        || player.has_item_cooldown(host, &gun.id) != Some(false)
        || loaded(&held) >= i32::from(gun.magazine)
    {
        return None;
    }
    let Some(slot) = player.selected_slot(host) else {
        return None;
    };
    let next = ammo::next(host, player, &gun, &held, loaded(&held));
    if next.is_none_or(|id| ammo::stacks(host, player, &id).is_empty()) {
        sound(host, player, "minecraft:block.dispenser.fail", 0.6, 1.4);
        return None;
    }
    RELOADS.guard().push(Reload {
        player: player.uuid(),
        gun: gun.clone(),
        slot,
        left: gun.reload,
    });
    let _ = player.set_item_cooldown(host, &gun.id, gun.reload);
    // A gun with reload sounds plays them, timed; without them, the two game sounds remain, start
    // and finish.
    if gun.sounds.reload.is_empty() {
        sound(host, player, "minecraft:item.crossbow.loading_start", 0.8, 1.0);
    } else {
        play_reload_cues(host, player, &gun, -1, 0);
    }
    Some(gun.reload)
}

// Tick of the reloads in progress.
pub(super) fn tick_reloads(host: &mut dyn ServerHost) {
    let mut reloads = std::mem::take(&mut *RELOADS.guard());
    if reloads.is_empty() {
        return;
    }
    reloads.retain_mut(|reload| reload_step(host, reload));
    RELOADS.guard().extend(reloads);
}

// Plays the reload sounds falling between two moments of it (ticks from the start): `previous` exclusive,
// `now` inclusive. Those past the reload time never play, and a cancelled reload plays no more.
pub(super) fn play_reload_cues(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    gun: &Gun,
    previous: i32,
    now: i32,
) {
    for cue in due(&gun.sounds.reload, previous, now) {
        sound(host, player, &cue.name, cue.volume, cue.pitch);
    }
}

// One reload tick. Returns whether it goes on: not if the player left, switched gun or slot, or it
// finished.
pub(super) fn reload_step(host: &mut dyn ServerHost, reload: &mut Reload) -> bool {
    let Some(player) = host.player(reload.player) else {
        return false;
    };
    let same_gun = host
        .living(player.entity())
        .and_then(|living| living.hand_item(host, Hand::Main))
        .and_then(|held| gun_for(host, &held))
        .is_some_and(|gun| gun.id == reload.gun.id);
    if !same_gun || player.selected_slot(host) != Some(reload.slot) {
        let _ = player.remove_item_cooldown(host, &reload.gun.id);
        return false;
    }
    reload.left -= 1;
    let elapsed = reload.gun.reload - reload.left;
    play_reload_cues(host, player, &reload.gun, elapsed - 1, elapsed);
    if reload.left > 0 {
        return true;
    }
    finish_reload(host, player, &reload.gun, reload.slot);
    false
}

// Reload finished: moves ammo from the inventory to the gun until the magazine is full.
pub(super) fn finish_reload(host: &mut dyn ServerHost, player: PlayerRef, gun: &Gun, slot: usize) {
    let Some(held) = host
        .living(player.entity())
        .and_then(|living| living.hand_item(host, Hand::Main))
    else {
        return;
    };
    let have = loaded(&held).max(0);
    let mut needed = u32::from(gun.magazine).saturating_sub(have as u32);
    let mut taken = 0;
    let Some(round) = ammo::next(host, player, gun, &held, have) else {
        return;
    };
    for (index, stack) in ammo::stacks(host, player, &round) {
        if needed == 0 {
            break;
        }
        let take = needed.min(stack.count());
        let _ = player.set_inventory_slot(host, index, stack.shrink(take));
        needed -= take;
        taken += take;
    }
    if taken == 0 {
        return;
    }
    if let Some(new) = with_loaded(&held, have + taken as i32, Some(&round)) {
        let _ = player.set_inventory_slot(host, slot as u32, Some(new));
    }
    if gun.sounds.reload.is_empty() {
        sound(host, player, "minecraft:item.crossbow.loading_end", 0.8, 1.0);
    }
}
