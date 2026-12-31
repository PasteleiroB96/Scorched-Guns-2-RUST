# Changelog

## 1.0.5

- Updated to the Horizon Nightly of 2026-12-31 (b7fad5b).
- Performance: the first person animation no longer copies the bone names every frame.
- Performance: the vanilla crossbow is looked up once when checking whether an item is a gun.

## 1.0.4

- Performance: armed mobs and the mannequin read the player list of the dimension instead of searching all entities.
- Armed mobs and the mannequin ignore dead players.

## 1.0.3

- Performance: dropped guns now look for a mob to hold them, so empty handed mobs no longer search around them.
- Performance: the release build is optimized for speed instead of size.

## 1.0.2

- Updated the file header comments and the code map in the README.
- Fixed the shooter not hearing their own shot (unloaded gun in Creative).
- Code cleanup, no change in game: `guns.rs` split into smaller files and repeated code shared.

## 1.0.1

- Fixed `horizon-mod.toml` so the launcher can read it (registry only fields removed).
- Mobs with `NoAI` only hold the gun.
- Bullets, reloads, armed mobs and other per world state are no longer carried to the next world.
- Added the missing Antique Blueprint and subtitle texts; "Reloading..." in the HUD is now translated.
- Less repeated work when checking which item is a gun or ammo.
- Removed unused files and translated the remaining Portuguese comments and names.

## 1.0.0

- First full release of the Antique tier: five guns, real bullets with headshots, ammo files, armed mobs, ammo HUD.
- All the languages of the original mod; the blueprint screen follows the game language.
- English README and file summaries.
- Built for Minecraft 26.4.1.
- All code comments in English.
- Fixed the first person gun sway on jumps and falls.
- First person: with a two handed gun the off hand item is held in the gun's support hand (not shields), and interactions are done by the off hand.
- Gun information in the tooltip, a basic gun with ammo in the bonus chest, camera tilt when strafing (with a setting) and first person gun sway on jumps and falls.

## 0.15.19

- Headshots: any projectile through a creature's head deals 1.5x damage, with critical sparks and sound. Head boxes of 37 vanilla creatures from the original mod; others are measured from their eyes. Tag `scguns:no_head` excludes entity types.
- Fixed harmless shots being shown while the gun was on cooldown.
- Pointed dripstone is now simply broken by bullets (new tag `scguns:bullet_always_breaks`); what hangs below falls as in vanilla.

## 0.15.18

- Draw time of 8 ticks for rifles and shotguns after switching to them; pistols fire at once.
- Rifle: the bullet goes through one target (half damage after it); crouching still cuts the recoil.
- Heavy guns: push back targets within 3 blocks; firing downwards in the air gives a small jump.
- Wet powder: no shots under water, 15% misfire in the rain (players).
- Bullets put out candles and campfires and bring down stalactites.
- New gun fields `draw`, `pierce`, `steady`.

## 0.15.17

- Ammo HUD in the bottom right corner: ammo icon, rounds in the gun / capacity (red when empty), total in the inventory (infinity in Creative), and a reloading notice.
- Armed mobs check line of sight every 4 ticks (and right before each shot); unloaded mobs are forgotten.

## 0.15.16

- Gun sounds are played by each client in the world and follow whoever made them; volume 100% up close, 75% at half range, silent at the range (10 blocks for handling, 32 for shots).
- Cheaper: gun items are recognised from a cache, mobs share the search for players, the smoke ring is one message, bullet holes are built once and hidden beyond 48 blocks.
- The delay meter is now a mod setting, off by default.

## 0.15.15

- Multi-pellet shots are much cheaper: nearby entities and blocks are looked up once per volley, impact sound, chips and smoke once per block, and all tracers go in one message. Damage unchanged. A forced door gets one push per shot.
- The temporary delay meter also shows the server's time for the shot.

## 0.15.14

- Recoil, flash and the shot sound happen on the click; the bullet flies its first stretch as soon as the server gets the shot. Other players now get the shot sound individually.
- Temporary delay meter in the action bar.
- Fixed the camera spinning when firing in the front third person view.
- Grass blocks, podzol, mycelium and other soil no longer break.
- Forced doors work from both sides, open or closed.
- Third person: triggers lined up with the hand cannon.

## 0.15.13

- One file per ammo (`data/<ns>/ammo/`): which gun types it fits, damage multiplier, bonus against mobs or tags, effects, fire and freeze. Off hand first, no mixing in the magazine. Mobs and the mannequin use the ammo held in their off hand.

## 0.15.12

- One file per gun: `type` (`pistol`, `rifle`, `shotgun`) fills in everything the file does not say; new shortcuts `shoot_particles` and `smoke`. The five guns are converted and read the same values as before.

## 0.15.11

- Bullet impacts: sound by material and block chips; bells ring, targets give redstone for a second, TNT ignites; water splashes and slows bullets.
- Player shots make noise: sculk sensors hear them, animals flee and hostile mobs may target the shooter (20 blocks, 25%).
- Five death messages (damage types `scguns:bullet_*`, in `#minecraft:is_projectile`). Advancements left out: the game crashed on world join with the first set of data files.

## 0.15.10

- Breaking a beehive or bee nest with a bullet releases its bees, angry at the shooter; a full composter drops its bone meal.
- Heavy guns force closed iron doors: shot from the pushing side they swing open, shot against the frame they break (new tag `scguns:bullet_forced_doors`).

## 0.15.9

- Bullet holes are now an irregular pixelated mark, different per hit point.
- Bullets no longer break targets, slime, honey, carpets, dried kelp, magma, mushroom blocks or suspicious gravel. Beds and composters only break with the heavy guns (new tag `scguns:bullet_heavy_only`, gun field `heavy`).

## 0.15.8

- Third person: musket 2 units further forward, flintlock pistol 1 unit lower.

## 0.15.7

- Test dummy: a `minecraft:mannequin` holding a gun fires once at the nearest player when right-clicked with an empty hand; sneaking toggles continuous fire. It picks up dropped guns, drops them on death, keeps each gun’s magazine and reload (infinite reserve) and aims perfectly, leading the target.

## 0.15.6

- Third person: all five guns sit 3 units higher and 4 units further forward (`display` of the item models). Not tested in game yet.

## 0.15.5

- A pillager holding a gun now holds a real crossbow that looks like the gun (`item_model`), so the game itself raises its arms; its crossbow goal is removed, and it drops the original gun on death.
- Fixed the fast up and down head movement of armed mobs: they now look at the target's eyes, as the game's own look goals do.

## 0.15.4

- Skeletons, zombies and pillagers (including modded ones, by entity type tag or name) pick up dropped guns when their main hand is empty, and drop them back on death. Infinite ammo. Skeletons: 64 blocks, perfect aim with lead, strong recoil. Zombies: 16 blocks, poor aim, no recoil. Pillagers: 40 blocks, good aim, no penalty.
- Bullets keep flying after their shooter dies or leaves.

## 0.15.3

- Flintlock pistol and hand cannon are held in third person with a custom one-arm pointing pose that follows the look pitch (`"pose": "point"` in the bone model; vanilla `spear` only aims with real spears); the long guns keep the loaded crossbow pose. Not tested in game yet.

## 0.15.2

- Shields against bullets, decided by the mod from the bullet's direction: pistol costs 5 durability; musket 10 with a 25% chance to disable the shield for 5 s; hand cannon, blunderbuss and doublet 10 and always disable it. Paid once per shot, not per pellet (new `shield` block of a gun).

## 0.15.1

- Bullets respect `/tick freeze` and `/tick step`: after the first segment they wait, shown as a short streak.
- A bullet can hit its own shooter after leaving the muzzle (first tick ignored).
- Build fix in `bullets.rs` (`WorldQuad::new`).

## 0.15.0

- Real bullets replace the arrows. The server flies each one itself (no entity): block and creature hits, damage falloff, fragile blocks breaking, no gravity by default (new optional `gravity` field of a gun).
- Every client draws a tracer and a small dark bullet hole (10 s), and hears a flyby sound for bullets passing close.
- Bullets no longer trigger projectile hooks of other mods, and only hit living entities (not boats, crystals or item frames).

## 0.14.1

- First person arms on the other four guns: flintlock pistol, hand cannon, blunderbuss and doublet (data only, `arms` block and `idle` clip).

## 0.14.0

- First person arms, on the musket only for now: the player's arm and sleeve (own skin, wide or slim) are drawn at the `left_arm` and `right_arm` bones with the original scale and offset (new `arms` block of the bone model), and follow the clips. An `idle` clip gives their rest pose.
- The smoke ring is now centered on the muzzle, in front of the shooter, instead of around the eyes.

## 0.13.3

- First person muzzle flash is now drawn with the gun (new `flash` block in each bone model), at full brightness, with a random roll and mirroring, using the original `muzzle_flash_1` texture. It follows the camera instead of staying in the world. The shooter's own flash particle is hidden once the drawn one works; other players and F5 still see the particle.
- Gun smoke uses the vanilla campfire smoke textures (`big_smoke_0` to `11`) and, as in the original, opens as a ring around the shooter's eyes (new `ring` field of a burst): 15 puffs for the pistol and hand cannon, 25 for the others.

## 0.13.2

- The flash is easier to see. It was drawn at the same point and at the same time as the smoke, and particles that fade are mixed by distance, so the smoke could cover it. Now the smoke leaves 5 ticks (0.25 s) after the flash, which lives 3 or 4 ticks, so they never share a frame; and the flash has three layers, each one 0.08 blocks closer to the camera than the last, so for whoever shoots there is always one in front. Two new optional fields of each burst of `particles` do this: `delay` (ticks after the shot, 0 to 100) and `offset` (a `[right, up, forward]` shift of that burst alone, like `muzzle`). A burst that waits stays in a queue that the server tick empties, and a player who left before its time drops it.
- The smoke is now a particle of the mod, `scguns:gun_smoke`. The smoke of the campfire of the game lives about 15 seconds and rises almost still, and the `horizon:behaviour` block, which sets the life, the size and the fade, only works on the particles of the mod. It lives 80 ticks (4 seconds), grows from 0.12 to 0.5 blocks (half width), fades from 0.8 of opacity to nothing, rises a little and drifts at random with a friction of 0.95, and its picture goes through 6 frames of a grey puff that crumbles (`textures/particle/gun_smoke_0.png` to `_5.png`, 16 by 16, made for this). The guns send 12 puffs with a `spread` of 0.2 and a `speed` of 0.03 (the speed is what makes the cloud open up), 5 ticks after the shot.
- The shot is heard from farther. New `fire_volume` in the `sounds` block of a gun (default 1, up to 4). In the game the reach of a sound is 16 blocks times the volume (never less than 16) and the sound fades in a straight line to nothing at that limit, so with a volume of 1 the shot arrived mute at 16 blocks. The five guns now have a `fire_volume` of 2, which reaches 32 blocks and is still half loud at 16. A volume above 1 does not make the shot louder up close.
- `[native]` of `horizon-mod.toml` now points to the build of the updated game: `horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"` and `mixins = "f1bb66f353cf67f2aa4665293fc75c8d91186fc7"`.
- How it was checked: 7 tests for the sounds (one of them for the volume) and 8 for the particles (the new fields, their limits and every way a file can be wrong), the exact text of the new functions of `guns.rs` compiled against a simulated SDK and run in a test (the flash layers go out at once and at their own points, the smoke goes out at the fifth tick and only once, a player who leaves drops it, a gun without particles or a missing key sends nothing, and the volume of the shot is the one of the gun), and a test reads the five gun files as they are delivered. The syntax of the files was checked with rustfmt. The whole project was not compiled here, so the first build is the real test. What cannot be known without running: how the flash looks now in first person, and how big and how long the cloud looks; `offset`, `delay`, `count`, `spread`, `speed` and `fire_volume` are the numbers to adjust.

## 0.13.0

- Particles. Each shot now throws a muzzle flash and a puff of smoke from the barrel, and the players nearby see them too. Like the sounds, they are data of each gun, so a new gun or an addon sets its own without touching code. A gun file has two new optional fields: `particles`, a list of bursts (`type`, and optionally `count` from 1 to 64, `spread` from 0 to 4 blocks and `speed` from 0 to 2), and `muzzle`, a `[right, up, forward]` shift in blocks (-4 to 4), in the frame of the look of whoever shoots, that moves the point the particles come from. A wrong type, a wrong number or a badly formed burst is skipped and the rest keeps working. How to use it, and how to add a type, is in the README.
- Where they come from: the shot point of the arrow, plus `muzzle`. The arrow is born in the middle of the crosshair (0.8 blocks ahead of the eyes), so without a shift the flash and the smoke would cover the aim. The `muzzle` of each of the five guns was calculated from its geometry: where the front of the barrel is in the rest pose, with the hold shift of 0.11.0. They are `[0.27, -0.03, 0.26]` for the pistol, `[0.26, -0.03, 0.55]` for the musket, `[0.27, -0.08, 0.28]` for the hand cannon, `[0.25, -0.08, 0.42]` for the blunderbuss and `[0.27, -0.07, 0.4]` for the doublet. While aiming the gun moves to the center and the particles stay where the barrel was at rest.
- The flash is a particle of the mod, `scguns:muzzle_flash`, described only by a JSON (`assets/scguns/particles/muzzle_flash.json`) with the `horizon:behaviour` block: it lives 3 ticks (about the 0.2 s of the flash of the original), grows from 0.25 to 0.35 blocks and fades out. Its picture is the `muzzle_flash_1` star of the original, put in a square frame of 64 by 64 so that it does not get squashed (`textures/particle/muzzle_flash_1.png`, 738 bytes). The smoke is the game `campfire_cosy_smoke`, 15 particles, as in the original, but with a `spread` of 0.3 and not 0.7: the original spread was its own number and here it is the size of the cloud, and 0.7 would be a cloud of more than a block in front of the eyes.
- Not done, on purpose: the `eject_casing` and `loaded` effects of the original animations (they are for guns with casings), and the `glow` bones of the geometry, which the original also hides in code.
- The types a gun can use are a fixed list, `KNOWN` in `src/particles.rs`: the game only resolves particles when the mod registers, before the data of the guns exists, so each one is asked for there. The list has the flash and nine particles of the game (`campfire_cosy_smoke`, `campfire_signal_smoke`, `smoke`, `large_smoke`, `flame`, `small_flame`, `poof`, `cloud` and `crit`), and a type that is not in it is skipped. A name that does not exist makes the game refuse the registry of all the particles, so the list has only names that are sure. The particles of the mod are only drawn by clients of Horizon, and their light is the light of the place, so the flash is darker at night.
- How it works in the code: a new small module, `src/particles.rs`, reads the fields, has the list of types and finds the point of the barrel, and `guns.rs` asks for the keys when the mod registers (`register_particles`, called from `register` in `lib.rs`) and sends the bursts after the shot (`spawn_particles`, with `LevelRef::send_particles`).
- How it was checked: `particles.rs` has 7 tests (the fields and their limits, everything that can be wrong in a file, the list of types and the point of the barrel looking south, east, up and tilted), the exact text of the new functions of `guns.rs` was compiled against a simulated SDK with the signatures of the real API of the build `7ec3f5b` and run in a test (the registry asks for each type once and keeps the keys, each burst goes with the key of its type at the point of the barrel, a gun without particles or a player without level sends nothing, and a missing key does not break), and a test reads the five gun files as they are delivered. The syntax of the files was checked with rustfmt. The whole project was not compiled here, so the first build is the real test. What cannot be known without running: how big and how bright the flash and the smoke look in the game, and the `muzzle` and the `spread` are the values to adjust if they do not please.

## 0.12.0

- Sounds. The guns shoot and reload with the sounds of the original, and the sounds are data of each gun, so a new gun or an addon adds one without touching code. A gun file (`data/<namespace>/guns/<gun>.json`) has a new optional `sounds` block: `fire` is the shot sound (a gun without it gets `scguns:item.blackpowder.fire`), and `reload` and `shot` are lists of `[seconds, sound]` with an optional `volume` and `pitch` at the end. The `reload` ones play during the reload, counted from its start, and the `shot` ones play a little after the shot. A gun without reload sounds keeps the two game sounds it had (crossbow loading start and end), so it is never silent. A wrong name, a wrong type or a badly formed item of a list is skipped and the rest keeps working. How to add a sound is in the README.
- The six sounds the five guns use were taken from the original mod (CC0, the license is in `assets/scguns/sounds/sound_license.txt`): the gunshot, `gun_rustle`, `slap`, `rack`, `copper_jam` and `metal`, 76 KB in all, with their `sounds.json` and the subtitles in English and Portuguese. The gun data was written from the `sound_effects` of the original animations and not by hand: the pistol and the hand cannon have `gun_rustle` 0.21 s, `slap` 0.71, `rack` 1.5, `jam` 2.375 and `rack` 2.71; the musket has `rack` 1.5, `metal` 2.125 and `rack` 3.33, plus a `metal` 0.21 s after each shot; the blunderbuss has `slap` 0.67, `rack` 1.5, `jam` 2.125 and `rack` 3.33; the doublet has `slap` 0.67, `rack` 1.5, `jam` 2.125, `jam` 3.17 and `rack` 4.25. The `insert` of the musket reload (0.67 s) has no sound in the original either, so it was left out. The shot sound was the game rocket blast and is now the gunshot.
- How it works in the code: a new small module, `src/sounds.rs`, reads the block and says which sounds fall in each moment, and `guns.rs` only asks it. The server plays them by name when the time comes (the reload passes its ticks, and the `shot` ones wait in a queue that the server tick empties), and a cancelled reload or a player who left plays nothing more. The original played the reload sounds only for the player holding the gun, and here the players nearby hear them too.
- How it was checked: `sounds.rs` has 6 tests, including all the ways a file can be wrong, and the exact text of the new functions of `guns.rs` was compiled against a simulated server and run tick by tick in 5 tests (each sound at its tick and only once, sounds after the end of the reload never play, a cancelled reload plays no more, a gun without reload sounds keeps the two game sounds, the queue of the `shot` sounds and a player who left). The syntax of the files was checked with rustfmt. The whole project was not compiled here, so the first build is the real test. What cannot be known without running: whether the game plays a sound whose name belongs to the mod (`scguns:...`); the placeholders worked because they are game sounds.

## 0.11.0

- The rest pose of the guns now matches the original. In every side by side GIF the gun of the original was held in a different place than here, always by the same amount, in the rest pose, in the shot and in the reload alike. The original `idle` clip does not move the gun body in any of the five guns (all zeros), so the difference is not a pose of the bones but only where the gun sits in the hand. It was measured by fitting, for each gun, a move of the whole gun (3 shifts, 3 turns and a scale) over 7 frames of the original GIF, and the same fit on the GIF of this project gave nothing (shift 0, turn of about 1 degree, scale 0.99), which checks the method. The five guns agreed on the shift, which is about 0.29 blocks towards the center of the screen, 0.25 up and 0.14 closer, and the turns (2 to 3 degrees, in different directions) and the scales (0.99 to 1.04) are noise, so only the shift was kept. The depth is the least certain of the three (it went from 0.05 to 0.19 between guns).
- How it works: `hold` is a new optional field of `aim/<gun>.json` (a shift `[right, up, closer]` in blocks from the usual hand position of the game, default `[-0.29, 0.25, 0.14]`) and `animation::hold` gives it each frame, called from `guns.rs` for the guns drawn with a bone model. It fades out with the aim progress, so the aim pose, which was already set, ends exactly where it did before; with the left hand the side flips. Guns drawn by the game itself (without a bone model) are not touched. A gun can have its own `hold` in its `aim` file if its depth needs a touch.
- How it was checked: `animation.rs` was compiled against a stand-in of the SDK (only the types it uses) and the function was tested: right and left hand, no shift with the aim full, half of it at half, a `hold` in the JSON for one gun and the default without it. The syntax of `guns.rs` was checked with rustfmt. The whole project was not compiled here, so the first build is the real test.

## 0.10.4

- The locks no longer stop the mod when something fails somewhere else. The 57 places that did `lock().unwrap()`, `read().unwrap()` or `write().unwrap()` on the shared state (bullets, reloads, recoil, magazines, clips, models, the blueprint screen and the bench table) now call `guard()`, `read_guard()` or `write_guard()`, from the new small module `src/locks.rs`. A `Mutex` or `RwLock` is "poisoned" when a thread panics while holding it, and from then on every `unwrap()` on it panics too, so one failure could spread to the whole mod. The new calls use the data anyway (what is kept in these locks is simple: lists, counters, key and aim states), and the use is the same as before. Nothing else changed in the code: the files touched are `animation.rs`, `guns.rs`, `bench.rs`, `blueprint_screen.rs` and the module line in `lib.rs`.
- How it was checked: with the whitespace taken out, each touched file is equal to the old one once the new calls are turned back into the old ones; the syntax of each file was checked with rustfmt; and `locks.rs` was compiled with warnings denied and tested with all the ways the project uses a lock, including a poisoned one (it keeps working). The whole project was not compiled, because the SDK is not available where this was done, so the first build is the real test.

## 0.10.3

- Audit of the whole project (nothing broken found): all 85 JSON files are valid, the versions are the same in every file, the reload time of each gun matches its clip, no clip channel points to a missing bone, no texture or model refers to a file that is missing or is left without a use, both languages have the same keys, every key of the gun data files is read by the code and the numbers of the README match the data. What it found is below.
- The comment at the top of `src/guns.rs` was out of date: it said that every gun shoots one arrow and that the pellets would come later. It now describes the pellets of the Metralha guns (hand cannon, blunderbuss and doublet) and the one arrow of the others. Only comment lines changed, so no code changed.
- Lossless recompression of the four textures that gain the most: `gui/blueprint.png`, `gui/blueprint_check.png`, `item/doublet.png` and `item/gun/doublet.png` (about 18 KB less). Checked pixel by pixel (same mode, size and RGBA data).
- The `display` of the five bone models keeps only `firstperson_righthand`, the only field the engine reads (the left hand uses the same with the side flipped). The full `display` stays in the item models. The README says it.
- `Cargo.toml` has a lean release profile (`opt-level = "s"`, `lto`, `codegen-units = 1`, `strip`) to make the binary smaller. It is optional: if the build fails or Horizon builds with its own profile, the four lines can be deleted without any effect in the game. `panic = "abort"` was left out on purpose, because the way the engine loads the mod is not known and a panic must not close the game.
- New `.gitignore` (the repository had none): `/target/`, `/.horizon/` and system junk files.

## 0.10.2

- Removed the five texture copies in `assets/scguns/textures/animated/gun/` (blunderbuss, doublet, flintlock_pistol, handcannon and musket, 27 KB). They were identical, byte for byte, to the ones in `assets/scguns/textures/item/gun/`, which are the ones the models read, and nothing in the code or in the JSON files referred to them. The folder `animated` is gone with them. These files are not in the package: they have to be deleted by hand from the project.
- Texts of `horizon-mod.toml` updated: the comment of the first line and the `description` still said that the guns had no shot, and now they say that the five guns of the Antique level shoot, reload and animate. Nothing else of the file changed but the version.
- The README now says why the generic recoil exists. It is the fallback for a gun without a shot clip, in `gun_animations/shot/<gun>.json`, and it is kept on purpose: whoever makes a new gun can test it before making its clips, without the lack of recoil looking like broken code. It was looked at for removal in this polish and stays.
- Checked in this polish and left as it is: the code has no dead code worth removing (no `allow`, no TODO, no debug prints; the functions seen once are the callbacks the engine calls), and the `shot/` files are still used by the camera recoil and to find the guns. No Rust code changed in this release.
- Known and left aside: the cooldown of the item comes back from the start after leaving the world during a reload. Planned for 1.0: the reload animation of the doublet shows two balls even when only one is in the inventory.

## 0.10.1

- The doublet now fires one barrel per click. Before, a click released 18 pellets at once, which looked like both barrels firing together, while the idea of the gun is two barrels with one ball each and one shot at a time, as in the original. The `pellets` of `data/scguns/guns/doublet.json` goes from 18 to 9, so each click throws the pellets of one barrel and two clicks throw the 18 of before. The damage of a click does not change: the total damage of a shot (16, the one the original shows) is shared between the pellets, so each pellet now does 16 / 9 instead of 16 / 18. The spread (6 degrees), the time between the two shots (16 ticks) and the reload (97 ticks) are the same, and the hand cannon and the blunderbuss are not touched.
- The code of the click was checked and was already right: the client sends one request per press (holding the button does not repeat) and the server makes one shot per request and uses one loaded ball, so the doublet goes from 2/2 to 1/2. No Rust code changed in this release.
- Still open: the cooldown of the item comes back from the start after leaving the world during a reload.

## 0.10.0

- The flintlock pistol reload now lasts as long as in the original: 74 ticks (3.7 s) instead of 45, the length of its original reload clip (3.708 s). Side by side GIFs showed the same problem the other guns had: the movement lasted 2.23 s in this project against 3.67 s in the original, with the same sequence of movements and no difference in the path (the simulation of the drawing matched the project GIF with no offset). The `reload` of `data/scguns/guns/flintlock_pistol.json` is now 74, and as the guns with one shot wait for the whole reload before the next shot, the time between two shots of the pistol is 3.7 s as well. All five guns now have the reload time of the original clip.
- The five bone models (`gun_animations/model/<gun>.json`) are now written without indentation: same content, 155 KB before and 68 KB now. No Rust code changed in this release.
- Known and still open: the cooldown of the item comes back from the start after leaving the world during a reload (the reload is dropped but its cooldown is not removed), and the polish of the code and of the assets goes on in the next releases.

## 0.9.10

- The ammo ball is now drawn in the reload of all five guns. Side by side GIFs of the doublet showed only one of its two balls: the geometry has two mirrored ball cubes (`ball` and `ball2`) but the item model only had the one of `ball2`, so the `ball` bone was animated by the clip with nothing to draw. The same was true for the other four guns, whose `ball` cube was missing from their models (the doublet only showed a ball because of its `ball2`). This release adds the missing `ball` cube to the model of the pistol, the musket, the hand cannon, the blunderbuss and the doublet. It is data only (no Rust code changed): only the five `gun_animations/model/<gun>.json` files changed.
- The cube is converted from the original geometry with the same method as the rest. For every gun the conversion was first checked by rebuilding cubes that were already in the model (the ramrod and the hammer of each gun, and the `ball2` of the doublet), which came out with the same position, rotation and texture faces. In this check the rotation of a cube about X comes with the opposite sign of the geometry and the rotation about Z keeps it, as in the clips.
- At rest the ball stays hidden: in every gun the ball cube is completely inside the body of the gun (the original idle animation does not touch it either), and the clips of shoot, aim and draw do not move it. In the reload it appears at the muzzle, where the original hand holds it; the arms are still not drawn, so it will be seen without the hand for now.

## 0.9.9

- Bone model and animation clips for the doublet, the last gun without them: `gun_animations/model/doublet.json` and `gun_animations/clip/doublet.json`, with `shoot`, `aim_shoot`, `draw` and `reload`, converted the same way as the other guns. The cubes of the item model are the ones already used, so the aim pose stays valid. This is data only (no Rust code changed). The `gun_body` pairing that was pending turned out to be fine: the cubes are in the same order in the geometry and in the item model, and the only difference is that four cubes of `gun_body` (the ones with a 90 degree rotation on Z) already come with the rotation baked in the item model, which only made the first fit of scale and offset look wrong. Without them the fit has no error (scale 0.61343).
- The doublet reload is now 97 ticks (4.8 s), the length of its original reload clip (4.833 s), instead of 100. In the original GIF the movement lasts 4.84 s and the ammo counter goes from 0/2 to 2/2 at the end. Checked against that GIF with a simulation of the drawing: the barrels follow the same path in every moment, with the same constant offset of the whole gun as the other guns (the rest pose of the original, higher and more to the left, which stays for 1.0).
- The `inspect` clip of the doublet is not used yet.

## 0.9.8

- The musket reload now lasts as long as in the original: 78 ticks (3.9 s) instead of 50, the length of its original reload clip (3.917 s). Side by side GIFs showed the clip playing 1.59 times too fast (2.46 s in this project against 3.90 s in the original); the movement itself matched, so only the time changed. The `reload` of `data/scguns/guns/musket.json` is now 78, and as the guns with one shot wait for the whole reload before the next shot, the time between two shots of the musket is 3.9 s as well.
- The blunderbuss reload was checked against the original with a side by side GIF of this project (3.97 s against 4.0 s) and matches in time and movement. Its remaining difference, like the hand cannon and the musket, is a constant offset of the whole gun that comes from the rest pose of the original (higher and more to the left), which stays for 1.0.
- The doublet still has no bone model and no clips: it is next.

## 0.9.7

- The blunderbuss reload now lasts as long as in the original: 78 ticks (3.9 s) instead of 100, the length of its original reload clip (3.917 s), so the clip plays at its original speed instead of being stretched to 5 s. The `reload` of `data/scguns/guns/blunderbuss.json` is now 78; as the guns with one shot wait for the whole reload before the next shot, the time between two shots of the blunderbuss is 3.9 s as well.
- The hand cannon reload was checked against the original with side by side GIFs: the duration now matches (3.73 s against 3.77 s) and, after taking out a constant offset of the whole gun (the rest pose of the original sits higher and more to the left), the barrel and the ramrod follow the same path in every frame, so the clip and the rotation signs of the model are right. The offset itself is the known rest pose difference and is kept for 1.0.
- The musket (50 ticks) and the doublet (100) keep their times for now.

## 0.9.6

- The hand cannon reload now lasts as long as in the original: 74 ticks (3.7 s) instead of 45. Side by side GIFs of the original and of this project showed the reload clip played 1.65 times too fast: the original animation is 3.708 s long and the ammo counter only changes at its end, while the clip was squeezed into the old 45 ticks. The `reload` of `data/scguns/guns/handcannon.json` is now 74, so the clip plays at its original speed. As the guns with one shot wait for the whole reload before the next shot, the time between two shots of the hand cannon is now 3.7 s as well, the same as in the original.
- The other guns keep their times for now (musket 50 ticks, pistol 45, blunderbuss and doublet 100), and sounds, particles and the arms are still to come.

## 0.9.5

- Bone models and animation clips for the musket, the hand cannon and the blunderbuss, the same as the flintlock pistol got in 0.9.2 to 0.9.4. This release is data only (no Rust code changed): `gun_animations/model/<gun>.json` and `gun_animations/clip/<gun>.json` for each of the three guns, since the engine already accepts any gun that has those files. They were converted from the original geometry (`geo`) and animation files of Scorched Guns 2 1.5 with the same method as the pistol (the converter reproduces the pistol files exactly): the bones keep the original hierarchy and pivots, the cubes are the ones the item model already used (so the aim poses stay valid), and the clips `shoot`, `aim_shoot`, `draw` and `reload` carry the original keyframe values, with the same `rotation_signs` of `[-1, -1, 1]`.
- The blunderbuss `reload` clip also animates a bone called `gun_body2` that its geometry does not have (the original ignores it), so that channel was left out.
- The arms and the ball are still not drawn, so in the reload only the gun moves. The reload clip is stretched to each gun's reload time (musket 50 ticks, hand cannon 45, blunderbuss 100), while the original clips last about 78, 74 and 78 ticks. The doublet is next.

## 0.9.4

- Fixed the direction of the bone rotations. In 0.9.3 the reload turned the pistol muzzle down and out of the screen (the clip tilts the body 80 degrees about X, which only makes sense with the muzzle up); side by side frames of the original and of this project confirmed the X sign was inverted. The signs that take the clip rotations (X, Y, Z) to the drawing are now data in the model, `rotation_signs`, defaulting to `[-1, -1, 1]` (the original format inverts X and Y and keeps Z). X was confirmed by the frames; Y and Z follow the format's rule and can be flipped in the model file if a turn goes the wrong way.

## 0.9.3

- Bone animations on the flintlock pistol. New `clip` category of the animation folder: `gun_animations/clip/flintlock_pistol.json` holds the `shoot`, `aim_shoot`, `draw` and `reload` clips of the original animation file, converted to keyframes `[time in seconds, x, y, z, 1 if the curve is smooth]` per bone (`rotation` in degrees, `position`, `scale`), with the original values. The engine samples them (linear or catmull-rom) and applies them to the bones when drawing: a bone moves by `position`, then turns around its pivot in the order Z, Y, X, then scales. The conversion to the model space: positions use the model's `geo_scale` and mirror X; the rotation about X keeps its sign and the rotations about Y and Z are mirrored (found by checking that the recoil lifts the muzzle and the cocked hammer goes back).
- A shot plays `shoot` (`aim_shoot` while aiming) instead of the generic hand kick, when the gun has the clip; the camera recoil is unchanged. Switching to the gun plays `draw`. A reload plays `reload`: the server now tells the shooter's client when a reload started and how many ticks it takes (new `scguns:reload_start` message), and the clip is stretched to that duration. The arms and the ball are not drawn yet.

## 0.9.2

- The flintlock pistol model now has bones. `gun_animations/model/flintlock_pistol.json` is made of 19 bones taken from the original geometry (`geo/item/gun/flintlock_pistol.geo.json`): each bone has a `name`, a `parent`, a `pivot` and the `cubes` it carries (the same elements the item model had, one by one, grouped by the bone that owns them: gun_body 14, ram 1, hammer 1, wooden_stock 7). The pivots were converted to the item model space (the item model is the geometry scaled by 0.7968 with the X axis mirrored, an exact fit). The engine draws the bones as a tree: a bone turns around its pivot and carries its children. Nothing is animated yet, so the pistol must look exactly as in 0.9.1; the animations come next. A model file with plain `elements` still works (one bone).

## 0.9.1

- Pilot of the bone/part engine, on the flintlock pistol only: its first-person hand is now drawn by the mod, box by box, from its item model (`assets/scguns/gun_animations/model/flintlock_pistol.json`, a copy of the item model; new `model` category of the animation folder), through `render_hand`'s own draw context (`push`, `translate`, `rotate_about`, `scale`, `cube`), replacing the game's drawing. The mod redoes what the game does for a held item (the hand's place, the display scale and the model center) and puts the aim pose, the shot kick and the walking bob cancel on top, so the pistol should look and move as before. If no box can be drawn (texture not found), the game draws it as usual. This is the base for the animated parts of the next versions.
- The pinned Horizon moved from `0a875da` (the removed 20 Nov update) to `f1bb66f` (nightly 2026-11-22). The SDK surface change is additive, so no code change was needed.

## 0.8.10

- The right mouse button no longer uses anything while a gun is in the main hand (every use attempt, press and repeat, is cancelled): aiming used to repeat the use every 4 ticks, placing the off-hand torch and opening doors. Aiming now needs the button held for 3 ticks. A quick click, released before that, is replayed with `click_mapping` so it works as a normal click (open a door, place a block, use the off-hand item).
- While aiming, the walking view bob is cancelled by 75% on the gun in the hand. The bob translation is read from the camera projection (the game multiplies the bob into it) and its opposite, scaled by the aim progress, is added to the hand pose. If the projection carries no bob, nothing changes.

## 0.8.9

- Gun stats moved out of the code into JSON, so add-ons and datapacks can add or change guns. Server data is read from `data/<namespace>/guns/<gun>.json` on every data reload (`/reload`), through a new server reload listener: `ammo`, `damage`, `wear`, `rate`, `magazine`, `reload`, `pellets`, `spread`, `speed`, `life` and `falloff` (`start`, `end`, `min`), all optional with defaults. The file name is the item id (`scguns:musket`). The five guns ship their files with the same values the table had.
- What only the client uses moved to the animation files: `zoom` into `aim/<gun>.json`, and the camera recoil (`camera_up`, `camera_side`) into `shot/<gun>.json`. The client now knows a gun by having one of those files. The server only tells the shooter's client that a shot fired (and whether it was aiming); the client takes the recoil from the gun it is holding. The recoil message no longer carries a gun number.
- Internally, guns are shared (`Arc`) instead of static, and a gun id is a string.

## 0.8.8

- The off-hand item now goes down while aiming and comes back up when the aim is released, with the same progress as the gun sliding to the center (so it looks like the usual hand-swap animation). It is set per gun in `aim/<gun>.json` with the new key `offhand_drop` (blocks; 0 or missing leaves the off hand alone): `0.7` for the flintlock pistol and the hand cannon, which the character holds with one hand. It only applies while the main hand holds one of our guns. The aim poses of the blunderbuss and the flintlock pistol are also updated to the values matched against the original (the other three guns were updated in 0.8.7).

## 0.8.7

- Aim poses matched to the original mod for three guns, by fitting the model silhouette to screenshots of the original: hand cannon `position [0.0025, -0.156, 0.2615]` `rotation [-0.3, 0.06, 0.02]`, doublet `position [-0.00235, -0.199, 0.3546]` `rotation [0.3, 0.01, 0.28]`, musket `position [0.0131, -0.1607, 0.1403]` `rotation [0, 0, 0]`. The blunderbuss and the flintlock pistol keep their previous values until they are matched too.

## 0.8.6

- The aim now ends where the file says, measured from the center of the screen. `aim/<gun>.json` uses `position` (`[right, up, toward you]` in blocks, `[0, 0, 0]` is the exact center) instead of `translation`; the engine adds the game's own hand offset (0.56 to the side of the hand and 0.52 down, with the side mirrored for left-handed players, read from the `main_hand_left` option) so the gun lands on the screen center for any resolution, field of view or main hand. The five guns ship a `y` that puts the top of the gun at the crosshair (musket -0.17, flintlock pistol -0.25, hand cannon -0.16, blunderbuss -0.28, doublet -0.28).

## 0.8.5

- Aim animation: holding the right mouse button now slides the gun from the hand toward the center of the screen (and back when released), drawn every frame with eased start and end. New folder `assets/<namespace>/gun_animations/aim/<gun>.json` with `translation` (blocks), `rotation` (degrees), `enter` and `exit` (ticks), read by the same engine and listener as the shot kick; a gun without a file uses a default aim pose. The aim pose adds to the shot kick. The field-of-view zoom of each gun is unchanged.
- Fixed the build: `guns.rs` called the `animation` module without importing it (`use crate::animation;`), so the compiler could not find it from inside the `guns` module.

## 0.8.4

- The animation folder and the keys of the animation files are now in English, to make add-ons and datapacks easier: the shot kick files moved from `gun_animations/tiro/` to `gun_animations/shot/`, and the keys `translacao`, `rotacao`, `subida` and `descida` became `translation`, `rotation`, `rise` and `fall`. The values are unchanged. The old `tiro` folder is no longer read and must be deleted.

## 0.8.3

- New animation engine in `src/animation.rs`: the first-person shot kick is now read from JSON files in `assets/<namespace>/gun_animations/tiro/<gun>.json` (keys `translacao` in blocks, `rotacao` in degrees, `subida` and `descida` in ticks), loaded through a client reload listener (resource packs can override them or add a gun's file; F3+T reloads). A gun without a file uses a default kick. The five guns ship files with the same values the code had. The hooks stay in `lib.rs` and forward to the engine; `guns.rs` only decides when a shot plays.

## 0.8.2

- Firing no longer plays the game's default arm swing. Cancelling the attack key does not stop the swing by itself, so the gun was lifted by the vanilla swing on every shot and it hid the new shot kick. The key event now has `swing_hand` turned off. As a result other players no longer see the arm swing when someone fires.

## 0.8.1

- Shot kick animation in the first person: when a shot fires, the gun in the main hand is pushed back and tilts its muzzle up, then returns smoothly, drawn every frame (not every tick) with the new `render_hand` hook. The kick follows the camera recoil of each gun (0.018 blocks and 1.4 degrees per degree of recoil) and is halved while aiming. Other players do not see it yet.

## 0.7.5

- The camera recoil climb is 50% faster: each tick it covers 75% of what is left to climb, instead of 50%, and the sideways drift moves at the same rate. The hold time and the way back are unchanged.

## 0.7.4

- Camera recoil timing: the climb now finishes in one step once less than 0.25 degrees are left, the camera stays raised for a short fixed time (2 ticks, restarted by every new shot, so bursts keep climbing) and then comes down, also finishing in one step at the end. Before, the slow tail of the climb made the camera seem to hover up for about half a second. The strength of the recoil is unchanged.

## 0.7.3

- Camera recoil is 50% stronger for every gun, both the climb and the sideways drift (flintlock pistol 3.75 degrees, musket 6.75, hand cannon 8.25, doublet 9, blunderbuss 9.75). Aiming still halves it and half of the climb still returns on its own.

## 0.7.2

- Camera recoil: each shot that actually fires makes the camera climb (flintlock pistol 2.5 degrees, musket 4.5, hand cannon 5.5, doublet 6, blunderbuss 6.5) with a small random sideways drift, then half of the climb returns on its own, so bursts make the aim creep upward. Aiming halves it. The server tells the shooter's client when a shot fired (new `scguns:recoil` message), so an empty gun or a gun on cooldown gives no recoil. The current view angles are read from the client camera (`ClientHost::camera`). The model kick of the gun in the hand is left for the animations.

## 0.7.1

- Aiming: holding the right mouse button with a gun in the main hand narrows the field of view (musket 0.6, flintlock pistol 0.8, scatter guns 0.9 of the normal field; the game eases the change), and the shot fired while aiming has half the pellet spread. The fire message now carries whether the player was aiming.

## 0.6.5

- Tightened the pellet spread of the scatter guns by about 40%: hand cannon 10 to 6 degrees, blunderbuss 5.75 to 3.5, doublet 10 to 6. The musket and flintlock pistol keep no spread. Damage, speed and falloff are unchanged.

## 0.6.4

- Fixed targets being pushed in several directions by multi-pellet guns. The game knocks a target back the way the projectile of the hit was travelling, and each pellet flies at a slightly different angle. The hit now comes from the shooter as the direct cause (like a melee hit), so every pellet pushes the target the same way, away from the shooter. If there is no shooter, the arrow is used as before.

## 0.6.3

- The damage falloff between the start and end distances is now a curve instead of a straight line: the loss grows with the square of the distance, so damage drops slowly at first and faster near the end, like the bullet's own drop. Start distance, end distance and minimum multiplier are unchanged.

## 0.6.2

- Damage falloff distances (start and end) are now 25% longer than in the original mod for all five guns, so a target no longer has to be almost touching the muzzle to take full damage (hand cannon: full damage up to 5 blocks instead of 4). The minimum damage multipliers are unchanged.

## 0.6.1

- Each gun now has its own bullet speed (musket 7, flintlock pistol 4, others 5 blocks per tick) and its own lifetime (musket 40, pistol 50, hand cannon 28, blunderbuss and doublet 35 ticks), taken from the original mod. Gravity stays on on purpose: bullets drop over distance and the guns do not reach far.
- Damage now falls off with the distance from where the shot was fired, like the original (`damageFalloffStart`, `damageFalloffEnd` and `damageFalloffMinMultiplier`), in a straight line between the start and the end distance.
- Single-bullet guns (musket and flintlock pistol) now deal their damage through the same hit handler as the pellets, so they also get the falloff.
- Bullets that stop or reach the end of their life are removed, so single bullets no longer stay stuck in blocks for a minute.
- Removed the fixed speed of 3 and the fixed 200-tick limit.
- Added this changelog.
