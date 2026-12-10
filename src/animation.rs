// O motor das animacoes das armas na mao (primeira pessoa): so o essencial para elas acontecerem.
// Cada animacao e um arquivo JSON em `assets/<namespace>/gun_animations/<tipo>/<arma>.json`, lido na recarga dos
// recursos (resource packs podem trocar ou acrescentar). Uma arma sem arquivo usa a animacao padrao do tipo.
// Tipos hoje: `shot` (o coice do tiro e o recuo da camera) e `aim` (onde a arma termina ao mirar e o zoom). Os hooks que o jogo chama ficam no lib.rs e so
// repassam para ca. Translacoes em blocos e rotacoes em graus, no espaco da mao: +x direita, +y cima, +z vem para o
// jogador, e um giro positivo no eixo x levanta o cano.

use mod_api::serde_json::{self, Value};
use mod_api::*;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex, RwLock};

// A pasta de assets lida, e as subpastas de cada tipo.
const DIRECTORY: &str = "gun_animations";
const SHOT: &str = "shot";
const AIM: &str = "aim";

// Um coice: a pose no pico e os ticks que ele leva para subir ao pico e para voltar, e o recuo da camera a cada tiro
// (`camera_up` e o quanto ela sobe e `camera_side` o desvio maximo para o lado, em graus).
#[derive(Clone, Copy)]
struct Shot {
    translation: [f32; 3],
    rotation: [f32; 3],
    rise: f32,
    fall: f32,
    camera_up: f32,
    camera_side: f32,
}

// A mira: onde o centro da arma termina com a mira cheia, `position` em blocos medido a partir do centro da tela
// ([direita, cima, perto de voce]; [0, 0, 0] poe a arma exatamente no centro), a rotacao nesse ponto, os ticks que
// ela leva para chegar (`enter`) e para sair (`exit`) e quantos blocos o item da outra mao desce enquanto se mira
// (`offhand_drop`; 0 deixa a outra mao como esta, para as armas que o personagem segura com as duas maos), e o
// quanto o campo de visao fecha ao mirar (`zoom`; 1 nao muda nada, menos que isso aproxima a imagem).
#[derive(Clone, Copy)]
struct Aim {
    position: [f32; 3],
    offhand_drop: f32,
    zoom: f32,
    rotation: [f32; 3],
    enter: f32,
    exit: f32,
}

// As animacoes de uma arma sem arquivo.
const DEFAULT_SHOT: Shot = Shot {
    translation: [0.0, 0.0, 0.1],
    rotation: [8.0, 0.0, 0.0],
    rise: 1.0,
    fall: 5.0,
    camera_up: 5.0,
    camera_side: 0.7,
};

const DEFAULT_AIM: Aim = Aim {
    position: [0.0, -0.2, 0.0],
    offhand_drop: 0.0,
    zoom: 0.85,
    rotation: [0.0, 0.0, 0.0],
    enter: 4.0,
    exit: 3.0,
};

// As animacoes lidas, pela id da arma (`scguns:musket`).
static SHOTS: RwLock<BTreeMap<String, Shot>> = RwLock::new(BTreeMap::new());
static AIMS: RwLock<BTreeMap<String, Aim>> = RwLock::new(BTreeMap::new());

// O coice que esta tocando: qual, quando comecou (em ticks do cliente) e a escala da pose.
#[derive(Clone, Copy)]
struct Playing {
    shot: Shot,
    start: u32,
    scale: f32,
}

static PLAYING: Mutex<Option<Playing>> = Mutex::new(None);

// O quanto da mira ja esta feita (0 a 1) e o instante (em ticks) do ultimo quadro que a conferiu.
struct AimState {
    amount: f32,
    at: f32,
}

static AIM_STATE: Mutex<AimState> = Mutex::new(AimState {
    amount: 0.0,
    at: -1000.0,
});

// Os ticks do cliente, para contar o tempo das animacoes.
static TICKS: AtomicU32 = AtomicU32::new(0);

pub fn tick() {
    TICKS.fetch_add(1, AtomicOrdering::Relaxed);
}

// Onde o jogo poe o item na mao principal em primeira pessoa, em relacao ao centro da tela: 0,56 bloco para o lado
// da mao (a direita; a esquerda para quem joga canhoto) e 0,52 para baixo. A mira desfaz isso para a arma terminar
// onde `position` diz.
const HAND_SIDE: f32 = 0.56;
const HAND_DOWN: f32 = 0.52;

// Que parte do balanco do andar a mira desfaz (0,75 = a arma balanca 75% menos na tela).
const BOB_CANCEL: f32 = 0.75;

// O instante atual em ticks, com a fracao do tick que ja passou.
fn now(partial: f32) -> f32 {
    TICKS.load(AtomicOrdering::Relaxed) as f32 + partial
}

// A id da primeira arma que as animacoes conhecem e para a qual `matches` diz que sim (a arma e conhecida no cliente
// pelos arquivos de animacao: `aim/` ou `shot/`).
pub fn find_gun(matches: impl Fn(&str) -> bool) -> Option<String> {
    let aims = AIMS.read().unwrap();
    let shots = SHOTS.read().unwrap();
    let found = aims
        .keys()
        .chain(shots.keys())
        .find(|id| matches(id.as_str()))
        .cloned();
    found
}

// O quanto o campo de visao fecha ao mirar com a arma.
pub fn zoom(gun: &str) -> f32 {
    AIMS.read()
        .unwrap()
        .get(gun)
        .map_or(DEFAULT_AIM.zoom, |aim| aim.zoom)
}

// O recuo da camera da arma a cada tiro: (quanto sobe, desvio maximo para o lado), em graus.
pub fn camera_kick(gun: &str) -> (f32, f32) {
    let shot = SHOTS
        .read()
        .unwrap()
        .get(gun)
        .copied()
        .unwrap_or(DEFAULT_SHOT);
    (shot.camera_up, shot.camera_side)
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
fn shot_curve(ticks: f32, rise: f32, fall: f32) -> f32 {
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

// Quanto da mira vale agora (0 a 1, com o comeco e o fim amaciados). Avanca pelo tempo que passou desde o ultimo
// quadro: `enter` ticks para ir a 1 enquanto se mira, `exit` ticks para voltar a 0 depois. Um intervalo longo sem
// quadros (a arma saiu da mao) recomeca do zero.
fn aim_amount(aim: &Aim, aiming: bool, at: f32) -> f32 {
    let mut state = AIM_STATE.lock().unwrap();
    let mut elapsed = at - state.at;
    if elapsed > 20.0 {
        state.amount = 0.0;
        elapsed = 0.0;
    }
    let elapsed = elapsed.max(0.0);
    let rate = if aiming {
        1.0 / aim.enter.max(0.01)
    } else {
        -1.0 / aim.exit.max(0.01)
    };
    state.amount = (state.amount + rate * elapsed).clamp(0.0, 1.0);
    state.at = state.at.max(at);
    state.amount * state.amount * (3.0 - 2.0 * state.amount)
}

// O item da outra mao desce da tela enquanto se mira e sobe ao sair da mira, junto com a arma (o mesmo progresso).
// Chamado a cada quadro para a mao secundaria quando a mao principal tem a arma.
pub fn offhand(gun: &str, translation: &mut [f32; 3]) {
    let aim = AIMS.read().unwrap().get(gun).copied().unwrap_or(DEFAULT_AIM);
    if aim.offhand_drop <= 0.0 {
        return;
    }
    let amount = AIM_STATE.lock().unwrap().amount;
    translation[1] -= aim.offhand_drop * amount * amount * (3.0 - 2.0 * amount);
}

// Soma a mira e o coice a pose da mao neste quadro. `partial` e a fracao do tick ja passada.
pub fn apply(
    gun: &str,
    aiming: bool,
    left_handed: bool,
    bob: [f32; 2],
    partial: f32,
    translation: &mut [f32; 3],
    rotation: &mut [f32; 3],
) {
    let at = now(partial);
    let aim = AIMS.read().unwrap().get(gun).copied().unwrap_or(DEFAULT_AIM);
    let held = aim_amount(&aim, aiming, at);
    if held > 0.0 {
        let side = if left_handed { HAND_SIDE } else { -HAND_SIDE };
        let offset = [
            aim.position[0] + side,
            aim.position[1] + HAND_DOWN,
            aim.position[2],
        ];
        for axis in 0..3 {
            translation[axis] += offset[axis] * held;
            rotation[axis] += aim.rotation[axis] * held;
        }
        // O balanco do andar sacode a arma centrada na tela: desfaz uma parte dele enquanto se mira.
        translation[0] -= BOB_CANCEL * bob[0] * held;
        translation[1] -= BOB_CANCEL * bob[1] * held;
    }
    let Some(playing) = *PLAYING.lock().unwrap() else {
        return;
    };
    let ticks = TICKS
        .load(AtomicOrdering::Relaxed)
        .saturating_sub(playing.start) as f32
        + partial;
    let amount = shot_curve(ticks, playing.shot.rise, playing.shot.fall) * playing.scale;
    if amount > 0.0 {
        for axis in 0..3 {
            translation[axis] += playing.shot.translation[axis] * amount;
            rotation[axis] += playing.shot.rotation[axis] * amount;
        }
    }
}

// Uma lista de tres numeros do arquivo; um campo que falta usa o padrao.
fn read_triple(json: &Value, key: &str, default: [f32; 3]) -> [f32; 3] {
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
}

fn read_number(json: &Value, key: &str, default: f32) -> f32 {
    json.get(key)
        .and_then(Value::as_f64)
        .map_or(default, |value| value as f32)
}

fn read_shot(json: &Value) -> Shot {
    Shot {
        translation: read_triple(json, "translation", DEFAULT_SHOT.translation),
        rotation: read_triple(json, "rotation", DEFAULT_SHOT.rotation),
        rise: read_number(json, "rise", DEFAULT_SHOT.rise),
        fall: read_number(json, "fall", DEFAULT_SHOT.fall),
        camera_up: read_number(json, "camera_up", DEFAULT_SHOT.camera_up),
        camera_side: read_number(json, "camera_side", DEFAULT_SHOT.camera_side),
    }
}

fn read_aim(json: &Value) -> Aim {
    Aim {
        position: read_triple(json, "position", DEFAULT_AIM.position),
        rotation: read_triple(json, "rotation", DEFAULT_AIM.rotation),
        offhand_drop: read_number(json, "offhand_drop", DEFAULT_AIM.offhand_drop),
        zoom: read_number(json, "zoom", DEFAULT_AIM.zoom),
        enter: read_number(json, "enter", DEFAULT_AIM.enter),
        exit: read_number(json, "exit", DEFAULT_AIM.exit),
    }
}

// O leitor da pasta, registrado no lib.rs: le as animacoes a cada recarga dos recursos.
struct Listener;

impl ClientReloadListener for Listener {
    fn prepare(
        &self,
        context: &ClientReloadContext,
    ) -> Result<Box<dyn ReloadApply>, ReloadResourceError> {
        let mut shots = BTreeMap::new();
        let mut aims = BTreeMap::new();
        let shot_prefix = format!("{SHOT}/");
        let aim_prefix = format!("{AIM}/");
        for id in context.list() {
            let path = id.path();
            let (is_aim, name) = if let Some(name) = path.strip_prefix(shot_prefix.as_str()) {
                (false, name)
            } else if let Some(name) = path.strip_prefix(aim_prefix.as_str()) {
                (true, name)
            } else {
                continue;
            };
            // Um arquivo que nao le fica de fora, e o resto segue.
            let Some(json) = context
                .read(id)
                .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
            else {
                continue;
            };
            let key = format!("{}:{}", id.namespace(), name);
            if is_aim {
                aims.insert(key, read_aim(&json));
            } else {
                shots.insert(key, read_shot(&json));
            }
        }
        Ok(<dyn ReloadApply>::new(move || {
            *SHOTS.write().unwrap() = shots;
            *AIMS.write().unwrap() = aims;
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
