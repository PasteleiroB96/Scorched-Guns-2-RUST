// O motor das animacoes das armas na mao (primeira pessoa): so o essencial para elas acontecerem.
// Cada animacao e um arquivo JSON em `assets/<namespace>/gun_animations/<tipo>/<arma>.json`, lido na recarga dos
// recursos (resource packs podem trocar ou acrescentar). Uma arma sem arquivo usa a animacao padrao.
// Tipo hoje: `shot` (o coice do tiro). Os hooks que o jogo chama ficam no lib.rs e so repassam para ca.

use mod_api::serde_json::{self, Value};
use mod_api::*;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex, RwLock};

// A pasta de assets lida, e o tipo (subpasta) do coice.
const DIRECTORY: &str = "gun_animations";
const SHOT: &str = "shot";

// Um coice: a pose no pico (translation em blocos, rotation em graus; +z vem para o jogador e um giro positivo no
// eixo x levanta o cano) e os ticks que ele leva para subir ao pico e para voltar.
#[derive(Clone, Copy)]
struct Shot {
    translation: [f32; 3],
    rotation: [f32; 3],
    rise: f32,
    fall: f32,
}

// A animacao de uma arma sem arquivo.
const DEFAULT_SHOT: Shot = Shot {
    translation: [0.0, 0.0, 0.1],
    rotation: [8.0, 0.0, 0.0],
    rise: 1.0,
    fall: 5.0,
};

// Os coices lidos, pela id da arma (`scguns:musket`).
static SHOTS: RwLock<BTreeMap<String, Shot>> = RwLock::new(BTreeMap::new());

// O coice que esta tocando: qual, quando comecou (em ticks do cliente) e a escala da pose.
#[derive(Clone, Copy)]
struct Playing {
    shot: Shot,
    start: u32,
    scale: f32,
}

static PLAYING: Mutex<Option<Playing>> = Mutex::new(None);

// Os ticks do cliente, para saber ha quanto tempo o coice comecou.
static TICKS: AtomicU32 = AtomicU32::new(0);

pub fn tick() {
    TICKS.fetch_add(1, AtomicOrdering::Relaxed);
}

// Comeca o coice da arma (o tiro saiu). `scale` reduz a pose (mirando, por exemplo).
pub fn play_shot(gun: &str, scale: f32) {
    let shot = SHOTS
        .read()
        .unwrap()
        .get(gun)
        .copied()
        .unwrap_or(DEFAULT_SHOT);
    *PLAYING.lock().unwrap() = Some(Playing {
        shot,
        start: TICKS.load(AtomicOrdering::Relaxed),
        scale,
    });
}

// A forma do coice (0 a 1) `ticks` depois do inicio: sobe ao pico rapido e volta devagar.
fn curve(ticks: f32, rise: f32, fall: f32) -> f32 {
    let (rise, fall) = (rise.max(0.01), fall.max(0.01));
    if ticks <= 0.0 {
        0.0
    } else if ticks < rise {
        let u = ticks / rise;
        1.0 - (1.0 - u) * (1.0 - u)
    } else if ticks < rise + fall {
        let u = (ticks - rise) / fall;
        (1.0 - u) * (1.0 - u)
    } else {
        0.0
    }
}

// Soma o coice atual a pose da mao neste quadro. `partial` e a fracao do tick ja passada.
pub fn apply(partial: f32, translation: &mut [f32; 3], rotation: &mut [f32; 3]) {
    let Some(playing) = *PLAYING.lock().unwrap() else {
        return;
    };
    let ticks = TICKS
        .load(AtomicOrdering::Relaxed)
        .saturating_sub(playing.start) as f32
        + partial;
    let amount = curve(ticks, playing.shot.rise, playing.shot.fall) * playing.scale;
    if amount > 0.0 {
        for axis in 0..3 {
            translation[axis] += playing.shot.translation[axis] * amount;
            rotation[axis] += playing.shot.rotation[axis] * amount;
        }
    }
}

// Le um arquivo de coice. Um campo que falta usa o da animacao padrao.
fn parse_shot(bytes: &[u8]) -> Option<Shot> {
    let json: Value = serde_json::from_slice(bytes).ok()?;
    let triple = |key: &str, default: [f32; 3]| -> [f32; 3] {
        let Some(list) = json.get(key).and_then(Value::as_array) else {
            return default;
        };
        let mut out = default;
        for (slot, value) in out.iter_mut().zip(list) {
            if let Some(number) = value.as_f64() {
                *slot = number as f32;
            }
        }
        out
    };
    let number = |key: &str, default: f32| -> f32 {
        json.get(key)
            .and_then(Value::as_f64)
            .map_or(default, |value| value as f32)
    };
    Some(Shot {
        translation: triple("translation", DEFAULT_SHOT.translation),
        rotation: triple("rotation", DEFAULT_SHOT.rotation),
        rise: number("rise", DEFAULT_SHOT.rise),
        fall: number("fall", DEFAULT_SHOT.fall),
    })
}

// O leitor da pasta, registrado no lib.rs: le os coices a cada recarga dos recursos.
struct Listener;

impl ClientReloadListener for Listener {
    fn prepare(
        &self,
        context: &ClientReloadContext,
    ) -> Result<Box<dyn ReloadApply>, ReloadResourceError> {
        let mut shots = BTreeMap::new();
        let prefix = format!("{SHOT}/");
        for id in context.list() {
            let Some(name) = id.path().strip_prefix(prefix.as_str()) else {
                continue;
            };
            // Um arquivo que nao le fica de fora, e o resto segue.
            let Some(shot) = context.read(id).and_then(parse_shot) else {
                continue;
            };
            shots.insert(format!("{}:{}", id.namespace(), name), shot);
        }
        Ok(<dyn ReloadApply>::new(move || {
            *SHOTS.write().unwrap() = shots;
        }))
    }
}

pub fn register(event: &mut AddClientReloadListenersEvent<'_>) {
    if let (Ok(id), Ok(converter)) = (
        Identifier::parse("scguns:gun_animations"),
        FileToIdConverter::json(DIRECTORY),
    ) {
        let _ = event.listeners.add_listener(id, converter, Arc::new(Listener));
    }
}
