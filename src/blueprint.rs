// O Projeto Antigo: com ele na mao, o clique direito abre um menu que mostra as receitas da bancada,
// uma por pagina. "Definir receita" grava a escolhida dentro do proprio item.

use crate::bench;
use mod_api::*;
use std::{collections::HashMap, sync::Arc, sync::Mutex};

const ROWS: u8 = 6;
const PREV: i32 = 47;
const SET: i32 = 49;
const NEXT: i32 = 51;
// Onde cada ingrediente aparece no menu (a mesma disposicao da bancada), o blueprint e o resultado.
const GRID: [usize; 10] = [10, 11, 12, 13, 19, 20, 21, 22, 28, 30];
const BLUEPRINT_AT: usize = 15;
const RESULT_AT: usize = 25;

#[derive(Clone)]
struct View {
    window: i32,
    page: usize,
    hand: Hand,
}

// O menu que cada jogador tem aberto agora.
#[derive(Default)]
pub struct Views {
    by_player: Mutex<HashMap<u128, View>>,
}

pub struct Blueprint {
    pub views: Arc<Views>,
}

#[mod_api::horizon_part]
impl ItemPart for Blueprint {
    fn use_item(
        &self,
        host: HostSide<'_>,
        event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        // A pagina da receita que o Projeto ja guarda (ou a primeira).
        let set = active(&event.stack)
            .and_then(|id| bench::defs().iter().position(|def| def.result == id));
        let page = set.unwrap_or(0);
        match host {
            // A tela propria (blueprint_screen) abre no cliente, com o Projeto na mao principal.
            HostSide::Client(host) => {
                if !matches!(event.hand, Hand::Off) {
                    crate::blueprint_screen::open(host, page, set);
                }
            }
            // Provisorio: com o Projeto na mao secundaria abre o menu de bau antigo, que ainda e quem grava a receita.
            HostSide::Server(host) => {
                if matches!(event.hand, Hand::Off) {
                    open(host, &self.views, event.player, event.hand.clone(), page);
                }
            }
            #[allow(unreachable_patterns)]
            _ => {}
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

fn named(host: &dyn Host, id: &str, count: u32, name: Option<&str>) -> Option<ItemStack> {
    let key = host.item_key(&Identifier::parse(id).ok()?)?;
    let mut stack = ItemStack::new(key, count)?;
    if let Some(name) = name {
        let mut patch = Compound::new();
        patch.insert("minecraft:custom_name".into(), Tag::String(name.into()));
        let _ = stack.apply_components(&patch);
    }
    Some(stack)
}

pub(crate) fn display_id(id: &str) -> &str {
    if id == "#minecraft:planks" {
        "minecraft:oak_planks"
    } else {
        id
    }
}

fn page_items(host: &dyn Host, page: usize, selected: bool) -> Vec<Option<ItemStack>> {
    let def = &bench::defs()[page];
    let mut items: Vec<Option<ItemStack>> = vec![None; ROWS as usize * 9];
    for (i, need) in def.needs.iter().enumerate() {
        if let Some(id) = need {
            items[GRID[i]] = named(host, display_id(id), 1, None);
        }
    }
    items[BLUEPRINT_AT] = named(host, def.blueprint, 1, None);
    items[RESULT_AT] = named(host, def.result, def.count, None);
    items[PREV as usize] = named(host, "minecraft:arrow", 1, Some("Anterior"));
    items[NEXT as usize] = named(host, "minecraft:arrow", 1, Some("Proxima"));
    items[SET as usize] = if selected {
        named(host, "minecraft:lime_dye", 1, Some("Receita definida"))
    } else {
        named(host, "minecraft:emerald", 1, Some("Definir receita"))
    };
    items
}

// A receita da pagina e a que o item em maos guarda?
fn is_selected(host: &mut dyn ServerHost, uuid: u128, hand: Hand, page: usize) -> bool {
    ItemPlace::PlayerHand { player: uuid, hand }
        .stack(host)
        .and_then(|stack| active(&stack))
        .is_some_and(|id| id == bench::defs()[page].result)
}

fn open(host: &mut dyn ServerHost, views: &Views, uuid: u128, hand: Hand, page: usize) {
    let selected = is_selected(host, uuid, hand.clone(), page);
    let items = page_items(host, page, selected);
    if let Ok(Some(window)) = host.open_menu(
        uuid,
        ROWS,
        Text::literal("Projeto Antigo"),
        items,
        MenuReplace::CloseFirst,
    ) {
        views
            .by_player
            .lock()
            .unwrap()
            .insert(uuid, View { window, page, hand });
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
    let uuid = player.uuid();
    let Some(def) = bench::defs().get(page) else {
        return;
    };
    let Some(held) = (ItemPlace::PlayerHand {
        player: uuid,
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
    if save(host, uuid, Hand::Main, def.result) {
        // O som do bibliotecario trabalhando no atril, tocado no servidor na posicao do jogador.
        let entity = player.entity();
        if let (Some(level), Some(at)) = (host.entity_level(entity), host.entity_position(entity)) {
            let _ = host.level_play_sound(
                level,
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
fn stored_data(stack: &ItemStack) -> Compound {
    let Some(components) = stack.components() else {
        return Compound::new();
    };
    let nbt = components.as_nbt();
    match nbt.get(&"minecraft:custom_data".into()) {
        Some(Tag::Compound(data)) => data.clone(),
        _ => Compound::new(),
    }
}

// Grava a receita escolhida dentro do projeto que o jogador segura, sem apagar o resto do custom_data.
// Devolve se gravou.
// Escreve direto no espaco do inventario do jogador (player.set_inventory_slot). Retirar e colocar com
// ItemPlace::PlayerHand nao serve no Criativo: o jogo trata a mao como infinita, entao o projeto antigo
// ficava e uma copia nova aparecia (o ItemPlace::edit desta versao do jogo tambem cai nesse caminho).
fn save(host: &mut dyn ServerHost, uuid: u128, hand: Hand, result: &str) -> bool {
    let place = ItemPlace::PlayerHand { player: uuid, hand };
    let Some(old) = place.stack(host) else {
        return false;
    };
    let mut data = stored_data(&old);
    data.insert("recipe".into(), Tag::String(result.into()));
    let mut patch = Compound::new();
    patch.insert("minecraft:custom_data".into(), Tag::Compound(data));
    let mut new = old.clone();
    if new.apply_components(&patch).is_err() {
        return false;
    }
    let Some(player) = host.player(uuid) else {
        return false;
    };
    // Numeros do inventario: 0 a 8 e a barra de atalhos, 40 e a mao secundaria.
    let slot = match hand {
        Hand::Main => match player.selected_slot(host) {
            Some(selected) => selected as u32,
            None => return false,
        },
        Hand::Off => 40,
    };
    player.set_inventory_slot(host, slot, Some(new)).is_ok()
}

// Um clique no menu: Anterior, Proxima ou Definir receita.
pub fn clicked(host: &mut dyn ServerHost, views: &Views, uuid: u128, window: i32, slot: i32) {
    let Some(view) = views.by_player.lock().unwrap().get(&uuid).cloned() else {
        return;
    };
    if view.window != window {
        return;
    }
    let count = bench::defs().len();
    let page = match slot {
        PREV => (view.page + count - 1) % count,
        NEXT => (view.page + 1) % count,
        SET => {
            save(host, uuid, view.hand.clone(), bench::defs()[view.page].result);
            view.page
        }
        _ => return,
    };
    if let Some(stored) = views.by_player.lock().unwrap().get_mut(&uuid) {
        stored.page = page;
    }
    let selected = is_selected(host, uuid, view.hand, page);
    let items = page_items(host, page, selected);
    let _ = host.menu_set_items(uuid, window, items);
}
