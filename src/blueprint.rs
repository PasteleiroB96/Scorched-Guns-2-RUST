// O Projeto Antigo: com ele na mao principal, o clique direito abre a tela do mod (blueprint_screen). O
// servidor grava a receita escolhida dentro do proprio item, quando a tela manda o pedido.

use crate::bench;
use mod_api::*;

pub struct Blueprint;

#[mod_api::horizon_part]
impl ItemPart for Blueprint {
    fn use_item(
        &self,
        host: HostSide<'_>,
        event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        // A tela abre no cliente, e so com o Projeto na mao principal (e nela que a receita e gravada).
        if let HostSide::Client(host) = host {
            if !matches!(event.hand, Hand::Off) {
                // A pagina da receita que o Projeto ja guarda (ou a primeira).
                let set = active(&event.stack)
                    .and_then(|id| bench::defs().iter().position(|def| def.result == id));
                crate::blueprint_screen::open(host, set.unwrap_or(0), set);
            }
        }
        Some(InteractionResult::Consume)
    }
}

// A receita gravada no item, se houver: o id do resultado (scguns:musket).
pub(crate) fn active(stack: &ItemStack) -> Option<String> {
    let nbt = stack.components()?.as_nbt();
    let Tag::Compound(data) = nbt.get(&"minecraft:custom_data".into())? else {
        return None;
    };
    let Tag::String(id) = data.get(&"recipe".into())? else {
        return None;
    };
    Some(String::from_utf16_lossy(&id.0))
}

// O item que mostra um ingrediente: a tabua de uma tag aparece como carvalho.
pub(crate) fn display_id(id: &str) -> &str {
    if id == "#minecraft:planks" {
        "minecraft:oak_planks"
    } else {
        id
    }
}

// A mensagem da tela do Projeto Antigo: o jogador pede para gravar a receita da pagina `page` no Projeto que
// segura na mao principal. O servidor confere tudo, nao confia no que veio.
pub fn received(page: i32, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = cx.player().map_err(|_| "sem jogador".to_string())?;
    let host = cx.server_host().map_err(|_| "sem servidor".to_string())?;
    if let Ok(page) = usize::try_from(page) {
        set_recipe(host, player, page);
    }
    Ok(())
}

fn set_recipe(host: &mut dyn ServerHost, player: PlayerRef, page: usize) {
    let Some(def) = bench::defs().get(page) else {
        return;
    };
    let Some(held) = (ItemPlace::PlayerHand {
        player: player.uuid(),
        hand: Hand::Main,
    })
    .stack(host) else {
        return;
    };
    let blueprint = Identifier::parse(crate::BLUEPRINT)
        .ok()
        .and_then(|id| host.item_key(&id));
    if blueprint != Some(held.item()) {
        return;
    }
    if save(host, player, &held, def.result) {
        // O som do bibliotecario trabalhando no atril, tocado no servidor na posicao do jogador.
        if let (Some(level), Some(at)) = (player.level(host), player.entity().position(host)) {
            let _ = level.play_sound(
                host,
                "minecraft:entity.villager.work_librarian",
                at,
                SoundSource::Neutral,
                1.0,
                1.0,
            );
        }
    }
}

// Tudo o que o item ja guarda em custom_data (a receita antiga, dados de outros mods...).
pub(crate) fn stored_data(stack: &ItemStack) -> Compound {
    let Some(components) = stack.components() else {
        return Compound::new();
    };
    let nbt = components.as_nbt();
    match nbt.get(&"minecraft:custom_data".into()) {
        Some(Tag::Compound(data)) => data.clone(),
        _ => Compound::new(),
    }
}

// Grava a receita escolhida no projeto da mao principal, sem apagar o resto do custom_data. Devolve se gravou.
// Escreve direto no espaco do inventario (player.set_inventory_slot): retirar e colocar com ItemPlace nao
// serve no Criativo, onde o jogo trata a mao como infinita e o projeto antigo ficava e uma copia aparecia.
fn save(host: &mut dyn ServerHost, player: PlayerRef, held: &ItemStack, result: &str) -> bool {
    let mut data = stored_data(held);
    data.insert("recipe".into(), Tag::String(result.into()));
    let mut patch = Compound::new();
    patch.insert("minecraft:custom_data".into(), Tag::Compound(data));
    let mut new = held.clone();
    if new.apply_components(&patch).is_err() {
        return false;
    }
    // A mao principal e o espaco selecionado da barra de atalhos (0 a 8).
    let Some(slot) = player.selected_slot(host) else {
        return false;
    };
    player
        .set_inventory_slot(host, slot as u32, Some(new))
        .is_ok()
}
