// Os sons de uma arma, lidos do bloco `sounds` do arquivo dela (`data/<namespace>/guns/<arma>.json`). Tudo e
// opcional e nada aqui para o mod: um bloco que falta, um campo do tipo errado, um nome invalido ou um item mal
// formado de uma lista so deixa aquele som de fora, e o resto continua valendo.
//
//   "sounds": {
//     "fire": "scguns:item.blackpowder.fire",                    o som do tiro (sem ele vale DEFAULT_FIRE)
//     "fire_volume": 2.0,                                         o volume do tiro (padrao 1, ate 4); veja abaixo
//     "reload": [[0.21, "scguns:item.slap.slap"], [1.5, "scguns:item.rack.rack", 0.8, 1.0]],
//     "shot": [[0.21, "scguns:item.gun_sounds.metal"]]            sons que tocam logo depois do tiro
//   }
//
// Cada item de uma lista e `[segundos, som]` e, se quiser, `volume` e `tom` no fim (o padrao e 1 e 1). Os segundos
// contam do comeco da recarga (ou do tiro), como o `sound_effects` das animacoes, e viram ticks (20 por segundo).
// Os sons em si (`.ogg`) ficam em `assets/<namespace>/sounds/` e entram no `sounds.json` do namespace.
//
// O volume decide ate onde o tiro e ouvido: no jogo o alcance de um som e 16 blocos vezes o volume (nunca menos de 16)
// e ele enfraquece em linha reta ate sumir nesse limite. Com volume 1 o tiro chega mudo aos 16 blocos; com 2 chega
// ate 32 e aos 16 ainda toca pela metade. Um volume acima de 1 nao deixa o tiro mais alto de perto.

use mod_api::serde_json::Value;

// O som do tiro de uma arma sem o campo `fire`.
pub const DEFAULT_FIRE: &str = "scguns:item.blackpowder.fire";

// Quantos sons uma lista guarda e ate quantos segundos ela aceita: so para um arquivo errado nao encher a memoria.
const MAX_CUES: usize = 64;
const MAX_SECONDS: f64 = 600.0;

// Um som marcado no tempo: `at` e o tick (contado do comeco da recarga ou do tiro) em que ele toca.
#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    pub at: i32,
    pub name: String,
    pub volume: f32,
    pub pitch: f32,
}

#[derive(Debug, Clone, Default)]
pub struct GunSounds {
    fire: Option<String>,
    fire_volume: Option<f32>,
    // Os da recarga e os que tocam depois do tiro, em ordem de tempo.
    pub reload: Vec<Cue>,
    pub shot: Vec<Cue>,
}

impl GunSounds {
    pub fn read(json: &Value) -> GunSounds {
        let Some(block) = json.get("sounds") else {
            return GunSounds::default();
        };
        GunSounds {
            fire: block
                .get("fire")
                .and_then(Value::as_str)
                .filter(|name| valid(name))
                .map(str::to_string),
            fire_volume: block
                .get("fire_volume")
                .and_then(Value::as_f64)
                .filter(|volume| volume.is_finite())
                .map(|volume| volume.clamp(0.0, 4.0) as f32),
            reload: cues(block.get("reload")),
            shot: cues(block.get("shot")),
        }
    }

    // O som do tiro: o da arma ou o padrao.
    pub fn fire(&self) -> &str {
        self.fire.as_deref().unwrap_or(DEFAULT_FIRE)
    }

    // O volume do tiro: o da arma ou 1.
    pub fn fire_volume(&self) -> f32 {
        self.fire_volume.unwrap_or(1.0)
    }
}

// Um nome de som serve se for uma id de recurso do Minecraft: minuscula, numero e `_ . : / -`, com no maximo um `:`.
fn valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.matches(':').count() <= 1
        && name
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b':' | b'/' | b'-'))
}

fn cues(value: Option<&Value>) -> Vec<Cue> {
    let Some(list) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut cues: Vec<Cue> = list.iter().filter_map(cue).take(MAX_CUES).collect();
    // A ordem estavel mantem a do arquivo para dois sons no mesmo tick.
    cues.sort_by_key(|cue| cue.at);
    cues
}

fn cue(entry: &Value) -> Option<Cue> {
    let item = entry.as_array()?;
    let seconds = item.first()?.as_f64()?;
    if !(0.0..=MAX_SECONDS).contains(&seconds) {
        return None;
    }
    let name = item.get(1)?.as_str()?;
    if !valid(name) {
        return None;
    }
    let number = |index: usize| item.get(index).and_then(Value::as_f64).unwrap_or(1.0);
    Some(Cue {
        at: (seconds * 20.0).round() as i32,
        name: name.to_string(),
        // O mesmo limite do jogo: o tom vai de 0,5 a 2, e o volume nao passa de 4 aqui.
        volume: number(2).clamp(0.0, 4.0) as f32,
        pitch: number(3).clamp(0.5, 2.0) as f32,
    })
}

// Os sons que tocam entre dois momentos: os que tem `previous < at <= now` (em ticks desde o comeco).
pub fn due(cues: &[Cue], previous: i32, now: i32) -> impl Iterator<Item = &Cue> {
    cues.iter()
        .filter(move |cue| cue.at > previous && cue.at <= now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::serde_json::json;

    #[test]
    fn sem_bloco_vale_o_padrao() {
        let sounds = GunSounds::read(&json!({ "damage": 10 }));
        assert_eq!(sounds.fire(), DEFAULT_FIRE);
        assert_eq!(sounds.fire_volume(), 1.0);
        assert!(sounds.reload.is_empty() && sounds.shot.is_empty());
    }

    #[test]
    fn o_volume_do_tiro_vale_e_tem_limites() {
        let volume = |json: Value| GunSounds::read(&json!({ "sounds": json })).fire_volume();
        assert_eq!(volume(json!({ "fire_volume": 2.0 })), 2.0);
        assert_eq!(volume(json!({ "fire_volume": 99 })), 4.0);
        assert_eq!(volume(json!({ "fire_volume": -3 })), 0.0);
        assert_eq!(volume(json!({ "fire_volume": "alto" })), 1.0); // nao e numero: padrao
        assert_eq!(volume(json!({ "fire_volume": null })), 1.0);
        assert_eq!(volume(json!({})), 1.0);
    }

    #[test]
    fn le_o_bloco_completo_e_converte_para_ticks() {
        let sounds = GunSounds::read(&json!({ "sounds": {
            "fire": "scguns:item.meu.tiro",
            "reload": [[1.5, "scguns:item.rack.rack", 0.8, 1.2], [0.2083, "scguns:item.slap.slap"]],
            "shot": [[0.2083, "scguns:item.gun_sounds.metal"]]
        }}));
        assert_eq!(sounds.fire(), "scguns:item.meu.tiro");
        // em ordem de tempo, mesmo que o arquivo nao esteja
        assert_eq!(sounds.reload[0], Cue { at: 4, name: "scguns:item.slap.slap".into(), volume: 1.0, pitch: 1.0 });
        assert_eq!(sounds.reload[1], Cue { at: 30, name: "scguns:item.rack.rack".into(), volume: 0.8, pitch: 1.2 });
        assert_eq!(sounds.shot.len(), 1);
        assert_eq!(sounds.shot[0].at, 4);
    }

    #[test]
    fn o_que_esta_errado_e_ignorado_e_o_resto_segue() {
        let sounds = GunSounds::read(&json!({ "sounds": {
            "fire": "Nome Com Espaco",                          // invalido: volta ao padrao
            "reload": [
                [0.5, "scguns:item.slap.slap"],                  // ok
                "texto solto",                                   // nao e lista
                [],                                              // vazio
                ["1.0", "scguns:item.rack.rack"],                // segundos como texto
                [-1.0, "scguns:item.rack.rack"],                 // negativo
                [999999.0, "scguns:item.rack.rack"],             // longe demais
                [1.0, 42],                                       // nome que nao e texto
                [1.0, "A:B:C"],                                  // dois ':'
                [1.0, "MAIUSCULA:som"],                          // maiuscula
                [1.0],                                           // sem nome
                [2.0, "scguns:item.rack.rack", "alto", "agudo"], // volume e tom que nao servem: padrao
                [3.0, "scguns:item.rack.rack", 99.0, 0.01]       // fora dos limites: e preso a eles
            ],
            "shot": "nao e uma lista"
        }}));
        assert_eq!(sounds.fire(), DEFAULT_FIRE);
        assert_eq!(sounds.reload.len(), 3);
        assert_eq!(sounds.reload[0].at, 10);
        assert_eq!((sounds.reload[1].volume, sounds.reload[1].pitch), (1.0, 1.0));
        assert_eq!((sounds.reload[2].volume, sounds.reload[2].pitch), (4.0, 0.5));
        assert!(sounds.shot.is_empty());
    }

    #[test]
    fn tipos_errados_no_bloco_inteiro_nao_quebram() {
        for json in [json!({ "sounds": 5 }), json!({ "sounds": "x" }), json!({ "sounds": [1, 2] }), json!({ "sounds": null }), json!(null), json!([])] {
            let sounds = GunSounds::read(&json);
            assert_eq!(sounds.fire(), DEFAULT_FIRE);
            assert!(sounds.reload.is_empty() && sounds.shot.is_empty());
        }
    }

    #[test]
    fn uma_lista_enorme_e_cortada() {
        let list: Vec<Value> = (0..500).map(|i| json!([i as f64 * 0.01, "scguns:item.slap.slap"])).collect();
        assert_eq!(GunSounds::read(&json!({ "sounds": { "reload": list } })).reload.len(), MAX_CUES);
    }

    #[test]
    fn due_pega_so_o_que_passou_neste_intervalo() {
        let cues = vec![
            Cue { at: 0, name: "a".into(), volume: 1.0, pitch: 1.0 },
            Cue { at: 4, name: "b".into(), volume: 1.0, pitch: 1.0 },
            Cue { at: 4, name: "c".into(), volume: 1.0, pitch: 1.0 },
            Cue { at: 30, name: "d".into(), volume: 1.0, pitch: 1.0 },
        ];
        let names = |previous, now| due(&cues, previous, now).map(|c| c.name.as_str()).collect::<Vec<_>>();
        assert_eq!(names(-1, 0), ["a"]);            // o do tick 0 toca na partida
        assert_eq!(names(0, 1), Vec::<&str>::new());
        assert_eq!(names(3, 4), ["b", "c"]);        // dois no mesmo tick, na ordem do arquivo
        assert_eq!(names(4, 5), Vec::<&str>::new()); // nada repete
        // passando todos os ticks de uma recarga de 74, cada som toca uma vez so
        let mut played = Vec::new();
        for now in 0..=74 { played.extend(due(&cues, now - 1, now).map(|c| c.name.clone())); }
        assert_eq!(played, ["a", "b", "c", "d"]);
    }
}
