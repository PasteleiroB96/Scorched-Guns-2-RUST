// As particulas do tiro de uma arma (o clarao e a fumaca), lidas do arquivo dela (`data/<namespace>/guns/<arma>.json`).
// Tudo e opcional e nada aqui para o mod: um campo do tipo errado, um tipo de particula que o mod nao conhece ou um
// item mal formado so deixa aquele item de fora, e o resto continua valendo.
//
//   "particles": [
//     { "type": "scguns:muzzle_flash" },
//     { "type": "scguns:muzzle_flash", "offset": [0.0, 0.0, -0.08] },
//     { "type": "scguns:gun_smoke", "count": 12, "spread": 0.2, "speed": 0.03, "delay": 5 }
//   ],
//   "muzzle": [0.0, 0.0, 0.0]
//
// Cada item de `particles` e uma rajada: `type` e o tipo (precisa estar em KNOWN), `count` quantas (1 a 64, padrao 1),
// `spread` o quanto se espalham, em blocos (0 a 4, padrao 0), `speed` a velocidade (0 a 2, padrao 0), `delay` quantos
// ticks depois do tiro saem (0 a 100, padrao 0) e `offset` um deslocamento so dessa rajada, como o `muzzle` (padrao
// nenhum). Saem de onde a flecha nasce; `muzzle` ([direita, cima, a frente], em blocos, de -4 a 4) desloca esse ponto,
// no referencial do olhar de quem atira. O servidor as manda a todos que estao perto.

use mod_api::serde_json::Value;

// Os tipos de particula que uma arma pode usar. O jogo so resolve as particulas na hora do registro, antes de os
// dados das armas existirem, entao todas elas sao pedidas la (`guns::register_particles`) e um tipo que nao esta nesta
// lista nao pode ser usado. Para acrescentar um: ponha o nome aqui. Ele precisa existir de verdade: um nome do
// Minecraft que nao existe, ou um nome do mod sem o seu `assets/<namespace>/particles/<nome>.json`, faz o jogo
// recusar o registro de todas as particulas.
pub const KNOWN: &[&str] = &[
    "scguns:muzzle_flash",
    "scguns:gun_smoke",
    "minecraft:campfire_cosy_smoke",
    "minecraft:campfire_signal_smoke",
    "minecraft:smoke",
    "minecraft:splash",
    "minecraft:item",
    "minecraft:large_smoke",
    "minecraft:flame",
    "minecraft:small_flame",
    "minecraft:poof",
    "minecraft:cloud",
    "minecraft:crit",
];

// Quantas rajadas uma arma guarda: so para um arquivo errado nao encher a memoria.
const MAX_BURSTS: usize = 16;

// Uma rajada de particulas do tiro.
#[derive(Debug, Clone, PartialEq)]
pub struct Burst {
    pub name: String,
    pub count: i32,
    pub spread: f64,
    pub speed: f64,
    // Quantos ticks depois do tiro a rajada sai, e o deslocamento dela em relacao ao ponto do cano.
    pub delay: i32,
    pub offset: [f64; 3],
    // Raio de um anel horizontal em volta do ponto do cano; 0 = rajada comum.
    pub ring: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GunParticles {
    pub bursts: Vec<Burst>,
    // O ajuste do ponto do cano: [direita, cima, a frente], em blocos.
    pub muzzle: [f64; 3],
}

impl GunParticles {
    pub fn read(json: &Value) -> GunParticles {
        let bursts = json
            .get("particles")
            .and_then(Value::as_array)
            .map(|list| list.iter().filter_map(burst).take(MAX_BURSTS).collect())
            .unwrap_or_default();
        GunParticles {
            bursts,
            muzzle: triple(json.get("muzzle")),
        }
    }
}

fn burst(entry: &Value) -> Option<Burst> {
    let name = entry.get("type")?.as_str()?;
    if !KNOWN.contains(&name) {
        return None;
    }
    // Um numero que falta ou nao serve vale o padrao; um fora dos limites e preso a eles.
    let number = |key: &str, default: f64, min: f64, max: f64| {
        entry
            .get(key)
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite())
            .unwrap_or(default)
            .clamp(min, max)
    };
    Some(Burst {
        name: name.to_string(),
        count: number("count", 1.0, 1.0, 64.0).round() as i32,
        spread: number("spread", 0.0, 0.0, 4.0),
        speed: number("speed", 0.0, 0.0, 2.0),
        delay: number("delay", 0.0, 0.0, 100.0).round() as i32,
        offset: triple(entry.get("offset")),
        ring: number("ring", 0.0, 0.0, 4.0),
    })
}

// Uma particula do anel, com as contas do original: o deslocamento em relacao ao cano e a velocidade.
// `rolls` sao sorteios de 0 a 1.
pub fn ring_particle(ring: f64, spread: f64, rolls: [f64; 6]) -> ([f64; 3], [f64; 3]) {
    let [turn, reach, up, side, ahead, fast] = rolls;
    let angle = turn * std::f64::consts::TAU;
    let radius = ring * (0.8 + reach * 0.4);
    let offset = [
        angle.cos() * radius + (side - 0.5) * spread * 0.5,
        (up - 0.5) * spread,
        angle.sin() * radius + (ahead - 0.5) * spread * 0.5,
    ];
    let speed = 0.03 + fast * 0.02;
    let velocity = [offset[0] * speed, offset[1] * speed + 0.01, offset[2] * speed];
    (offset, velocity)
}

// Tres numeros finitos (de -4 a 4), ou nada (sem ajuste).
fn triple(value: Option<&Value>) -> [f64; 3] {
    let Some(list) = value.and_then(Value::as_array) else {
        return [0.0; 3];
    };
    if list.len() != 3 {
        return [0.0; 3];
    }
    let mut out = [0.0; 3];
    for (slot, item) in out.iter_mut().zip(list) {
        match item.as_f64().filter(|value| value.is_finite()) {
            Some(value) => *slot = value.clamp(-4.0, 4.0),
            None => return [0.0; 3],
        }
    }
    out
}

// O ponto do cano no mundo: `origin` (onde a flecha nasce) deslocado por `offset` = [direita, cima, a frente] no
// referencial de `look`, a direcao do olhar. Sem ajuste, ou com um olhar sem direcao, devolve `origin`.
pub fn muzzle_point(origin: [f64; 3], look: [f64; 3], offset: [f64; 3]) -> [f64; 3] {
    let length = (look[0] * look[0] + look[1] * look[1] + look[2] * look[2]).sqrt();
    if !(length > 1e-9) || offset == [0.0; 3] {
        return origin;
    }
    let forward = [look[0] / length, look[1] / length, look[2] / length];
    // A direita de quem olha: a frente vezes o "cima" do mundo. Olhando reto para cima ou para baixo nao ha direita
    // certa, e vale o leste.
    let (right_x, right_z) = (-forward[2], forward[0]);
    let flat = (right_x * right_x + right_z * right_z).sqrt();
    let right = if flat < 1e-6 {
        [1.0, 0.0, 0.0]
    } else {
        [right_x / flat, 0.0, right_z / flat]
    };
    // O "cima" de quem olha: a direita vezes a frente.
    let up = [
        right[1] * forward[2] - right[2] * forward[1],
        right[2] * forward[0] - right[0] * forward[2],
        right[0] * forward[1] - right[1] * forward[0],
    ];
    [
        origin[0] + right[0] * offset[0] + up[0] * offset[1] + forward[0] * offset[2],
        origin[1] + right[1] * offset[0] + up[1] * offset[1] + forward[1] * offset[2],
        origin[2] + right[2] * offset[0] + up[2] * offset[1] + forward[2] * offset[2],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::serde_json::json;

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
    }

    #[test]
    fn sem_bloco_nao_ha_particulas() {
        let particles = GunParticles::read(&json!({ "damage": 3 }));
        assert!(particles.bursts.is_empty());
        assert_eq!(particles.muzzle, [0.0; 3]);
    }

    #[test]
    fn le_as_rajadas_com_os_padroes_e_os_limites() {
        let particles = GunParticles::read(&json!({
            "particles": [
                { "type": "scguns:muzzle_flash" },
                { "type": "minecraft:campfire_cosy_smoke", "count": 15, "spread": 0.7 },
                { "type": "minecraft:smoke", "count": 9999, "spread": 99.0, "speed": -3.0 },
                { "type": "minecraft:flame", "count": "muitas", "spread": "largo" }
            ],
            "muzzle": [0.1, -0.2, 0.3]
        }));
        assert_eq!(particles.bursts.len(), 4);
        assert_eq!(particles.bursts[0], Burst { name: "scguns:muzzle_flash".into(), count: 1, spread: 0.0, speed: 0.0, delay: 0, offset: [0.0; 3], ring: 0.0 });
        assert_eq!(particles.bursts[1], Burst { name: "minecraft:campfire_cosy_smoke".into(), count: 15, spread: 0.7, speed: 0.0, delay: 0, offset: [0.0; 3], ring: 0.0 });
        assert_eq!((particles.bursts[2].count, particles.bursts[2].spread, particles.bursts[2].speed), (64, 4.0, 0.0));
        assert_eq!((particles.bursts[3].count, particles.bursts[3].spread), (1, 0.0)); // nao servem: padrao
        assert_eq!(particles.muzzle, [0.1, -0.2, 0.3]);
    }

    #[test]
    fn delay_e_offset_de_cada_rajada() {
        let particles = GunParticles::read(&json!({ "particles": [
            { "type": "scguns:gun_smoke", "count": 12, "delay": 5, "offset": [0.1, 0.2, -0.3] },
            { "type": "scguns:muzzle_flash", "delay": 9999, "offset": [99.0, -99.0, 0.0] },
            { "type": "scguns:muzzle_flash", "delay": -4, "offset": [0.1, 0.2] },
            { "type": "scguns:muzzle_flash", "delay": "logo", "offset": "perto" }
        ]}));
        assert_eq!((particles.bursts[0].delay, particles.bursts[0].offset), (5, [0.1, 0.2, -0.3]));
        assert_eq!((particles.bursts[1].delay, particles.bursts[1].offset), (100, [4.0, -4.0, 0.0])); // presos aos limites
        assert_eq!((particles.bursts[2].delay, particles.bursts[2].offset), (0, [0.0; 3]));           // negativo e deslocamento incompleto
        assert_eq!((particles.bursts[3].delay, particles.bursts[3].offset), (0, [0.0; 3]));           // nao sao numeros: padrao
    }

    #[test]
    fn o_que_esta_errado_e_ignorado_e_o_resto_segue() {
        let particles = GunParticles::read(&json!({
            "particles": [
                { "type": "minecraft:inexistente" },     // fora da lista
                { "type": "outro:addon" },               // fora da lista
                { "type": 5 },                           // nao e texto
                { "count": 3 },                          // sem tipo
                "texto solto",
                [],
                { "type": "minecraft:poof", "count": 2 } // o unico bom
            ],
            "muzzle": [1.0, 2.0]                          // com dois numeros so: sem ajuste
        }));
        assert_eq!(particles.bursts.len(), 1);
        assert_eq!(particles.bursts[0].name, "minecraft:poof");
        assert_eq!(particles.muzzle, [0.0; 3]);
        for muzzle in [json!(["a", 0, 0]), json!([0, 0, null]), json!("x"), json!(5), json!([[], 0, 0])] {
            assert_eq!(GunParticles::read(&json!({ "muzzle": muzzle })).muzzle, [0.0; 3]);
        }
        assert_eq!(GunParticles::read(&json!({ "muzzle": [99.0, -99.0, 0.0] })).muzzle, [4.0, -4.0, 0.0]);
    }

    #[test]
    fn tipos_errados_no_arquivo_inteiro_nao_quebram() {
        for json in [json!({ "particles": 5 }), json!({ "particles": "x" }), json!({ "particles": null }), json!(null), json!([])] {
            assert!(GunParticles::read(&json).bursts.is_empty());
        }
    }

    #[test]
    fn uma_lista_enorme_e_cortada() {
        let list: Vec<Value> = (0..200).map(|_| json!({ "type": "minecraft:smoke" })).collect();
        assert_eq!(GunParticles::read(&json!({ "particles": list })).bursts.len(), MAX_BURSTS);
    }

    #[test]
    fn a_lista_de_tipos_so_tem_nomes_certos() {
        // um nome repetido ou mal escrito faria o jogo recusar o registro de todas as particulas
        let mut sorted: Vec<&str> = KNOWN.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), KNOWN.len());
        assert!(KNOWN.iter().all(|name| name.matches(':').count() == 1 && name.bytes().all(|b| matches!(b, b'a'..=b'z' | b'_' | b':'))));
        assert!(KNOWN.contains(&"scguns:muzzle_flash") && KNOWN.contains(&"scguns:gun_smoke"));
    }

    #[test]
    fn o_anel_fica_no_raio_e_abre_para_fora() {
        for turn in [0.0, 0.25, 0.6, 0.99] {
            let (offset, velocity) = ring_particle(0.7, 0.0, [turn, 0.5, 0.5, 0.5, 0.5, 0.5]);
            assert!((offset[0].hypot(offset[2]) - 0.7).abs() < 1e-9 && offset[1] == 0.0);
            assert!(offset[0] * velocity[0] + offset[2] * velocity[2] > 0.0);
        }
    }

    #[test]
    fn o_ponto_do_cano_segue_o_olhar() {
        let origin = [10.0, 64.0, -5.0];
        // sem ajuste: o proprio ponto
        assert_eq!(muzzle_point(origin, [0.0, 0.0, 1.0], [0.0; 3]), origin);
        // olhando para o sul (+z): a direita de quem olha e o oeste (-x), a frente e +z, e cima e +y
        assert!(near(muzzle_point(origin, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]), [9.0, 64.0, -5.0]));
        assert!(near(muzzle_point(origin, [0.0, 0.0, 1.0], [0.0, 0.5, 0.0]), [10.0, 64.5, -5.0]));
        assert!(near(muzzle_point(origin, [0.0, 0.0, 1.0], [0.0, 0.0, 2.0]), [10.0, 64.0, -3.0]));
        // olhando para o leste (+x): a direita e o sul (+z)
        assert!(near(muzzle_point(origin, [1.0, 0.0, 0.0], [1.0, 0.0, 0.0]), [10.0, 64.0, -4.0]));
        // o tamanho do olhar nao importa
        assert!(near(muzzle_point(origin, [0.0, 0.0, 30.0], [1.0, 0.0, 0.0]), [9.0, 64.0, -5.0]));
        // olhando para cima ou sem direcao: nao ha NaN
        for look in [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 0.0], [0.3, 0.9, -0.2]] {
            assert!(muzzle_point(origin, look, [0.5, 0.5, 0.5]).iter().all(|v| v.is_finite()));
        }
        // inclinado para cima: a frente sobe junto com o olhar, e a direita continua horizontal
        let p = muzzle_point(origin, [0.0, 0.6, 0.8], [0.0, 0.0, 1.0]);
        assert!(near(p, [10.0, 64.6, -4.2]));
        assert!(near(muzzle_point(origin, [0.0, 0.6, 0.8], [1.0, 0.0, 0.0]), [9.0, 64.0, -5.0]));
    }
}
