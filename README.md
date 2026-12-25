# Scorched Guns para Horizon

Port do **Scorched Guns 2** (Ribs498 e equipe) para o **Horizon** (Minecraft Rust Edition, Minecraft 26.3).

**Versão 0.13.2 — nível Antigo, com disparo, recarga e física dos tiros.**

## Criar uma municao

`data/<namespace>/ammo/<id do item>.json`: so `fits` e obrigatorio.

```json
{ "fits": ["pistol", "rifle"], "damage": 1.0, "bonus": { "#minecraft:undead": 50 },
  "effects": [ { "id": "minecraft:glowing", "seconds": 5, "level": 1 } ], "fire": 0, "freeze": 0 }
```

`damage` multiplica o dano; `bonus`, so contra um mob ou tag; `effects`, `fire` e `freeze` valem uma vez por tiro. A arma usa a municao da mao esquerda primeiro e nao mistura duas no pente. O campo `ammo` numa arma faz ela aceitar so aquela.

## Criar uma arma

O arquivo `data/<namespace>/guns/<id do item>.json` só precisa do `type`; o resto é opcional e vale por cima do padrão do tipo.

```json
{ "type": "shotgun", "damage": 18, "magazine": 1, "shoot_particles": "minecraft:smoke" }
```

| `type` | Base | Já vem com |
|---|---|---|
| `pistol` | Pistola | escudo gasta 5, munição de pólvora e bala |
| `rifle` | Mosquete | escudo gasta 10 (25% de travar), 25 de fumaça |
| `shotgun` | Bacamarte | pelotas, arma pesada (porta de ferro, camas, composteira), trava o escudo, metralha |

`shoot_particles`: uma partícula ao atirar (só as que o mod conhece); `""` não põe nenhuma; sem o campo, valem o clarão e a fumaça do tipo. `smoke`: quantidade de fumaça. A pose em terceira pessoa ainda fica nos arquivos do modelo e do item.

## O que já funciona

- **Itens:** Projeto Antigo, Cano de Pedra, Seixos, Punhado de Pólvora, Pólvora e Bala e Metralha.
- **Armas (modelo 3D e pose de braço):** Mosquete, Pistola de Pederneira, Canhão de Mão, Bacamarte e Duplete.
- **Sons:** o tiro e os sons da recarga de cada arma, nos tempos das animações do original, lidos do bloco `sounds` do arquivo da arma (veja "Sons" mais abaixo).
- **Partículas:** o clarão e a fumaça de cada tiro, saindo do cano e visíveis a quem estiver perto, lidos do bloco `particles` do arquivo da arma (veja "Partículas" mais abaixo).
- **Bancada de Armas:** bloco com tela própria, 12 espaços e as receitas das 5 armas. Ela vira de frente para quem a coloca. Ao retirar a arma, gasta um de cada ingrediente (o Projeto Antigo fica). Só fabrica a arma cuja receita está gravada no Projeto Antigo; sem receita definida, não fabrica nada.
- **Projeto Antigo:** o clique direito, com ele na mão principal, abre a tela própria do mod: a folha azul com a grade da receita, o nome e a descrição da arma (em português) e os botões `<` e `>` para trocar de receita. "Definir receita" grava a receita no próprio item, sem apagar outros dados que ele guarde, e a folha ganha um visto verde quando a receita da página é a gravada. Trocar de receita toca o som de virar página do livro, e definir a receita toca o som do bibliotecário no atril. "Concluído" fecha a tela.

## Disparo e recarga

O clique **esquerdo** com uma arma na mão principal dispara uma bala de verdade, calculada pelo mod: voa reto, deixa um rastro, marca o bloco que acerta e zune ao passar perto. A arma leva a munição **carregada dentro dela** (1 bala no Mosquete, na Pistola de Pederneira, no Canhão de Mão e no Bacamarte, e 2 no Duplete). Sem bala carregada, o clique só faz o som de arma vazia. A tecla **R** (que você troca em Controles) recarrega: leva o tempo de cada arma (Mosquete 78 ticks, Pistola 74, Canhão de Mão 74, Bacamarte 78, Duplete 97) e passa a munição do inventário para a arma. Trocar de item ou de espaço durante a recarga a cancela. A munição é Pólvora e Bala no Mosquete e na Pistola de Pederneira, e Metralha nas outras três. As armas novas vêm vazias. No Modo Criativo não há munição nem recarga.

Entre dois tiros do mesmo carregador há uma espera curta (6 ticks, ou 16 no Duplete). O dano é o que o jogo original mostra em cada arma (Pistola 10, Mosquete 12, Canhão de Mão 15,5, Bacamarte 17 e Duplete 16). Cada tiro gasta 1 de durabilidade (256 em cada arma), e a arma quebra no fim. A bala quebra blocos frágeis por onde passa: tudo com dureza até 0,7 (tocha, vidro, Glowstone, lâmpada, trilho...), menos terra, areia, folhas, plantas e os outros blocos da lista `data/scguns/tags/block/bullet_unbreakable.json`. As armas de Metralha disparam várias pelotas por tiro, espalhadas num cone fechado (mais que o original, para o Survival) (Canhão de Mão: 18 pelotas em 6°; Duplete: 9 pelotas por clique, as de um cano, também em 6°; Bacamarte: 25 em 3,5°), e o dano total do tiro é o da arma, repartido por igual entre as pelotas (cada pelota que acerta causa a sua parte). As balas somem ao parar. Cada arma tem a sua velocidade (Mosquete 7 blocos por tick, Pistola 4, as outras 5) e a sua vida (Mosquete 40 ticks, Pistola 50, Canhão de Mão 28, Bacamarte e Duplete 35). A gravidade continua ligada: a bala cai aos poucos, então as armas não alcançam longe. O dano também cai com a distância até onde o tiro saiu, em curva: cai devagar no começo e cada vez mais rápido perto do fim (a perda cresce com o quadrado da distância, como a trajetória da bala). Ele começa a cair aos 35 blocos no Mosquete (até 75% aos 81,25), 15 na Pistola (45% aos 37,5), 5 no Canhão de Mão (20% aos 15), 7,5 no Bacamarte (30% aos 22,5) e 7,5 no Duplete (20% aos 20). Essas distâncias são as do original aumentadas em 25%, para o Survival. Segurar o botão direito com uma arma na mão (por uns 3 ticks) mira, e enquanto se mira o botão não usa nada (nada de por tocha ou abrir porta); um clique rápido, solto antes disso, funciona como um clique normal. Mirar também: a imagem se aproxima (Mosquete bastante, Pistola um pouco, as armas de Metralha menos) e as pelotas saem com metade da dispersão. Cada tiro que sai dá recuo na câmera: ela sobe (Pistola 3,75°, Mosquete 6,75°, Canhão de Mão 8,25°, Duplete 9°, Bacamarte 9,75°), desvia um pouco de lado, fica levantada um instante (2 ticks) e metade da subida volta sozinha, então uma rajada faz a mira derivar para cima. Mirando, o recuo cai pela metade. Em primeira pessoa, ao mirar a arma desliza da mão para o centro da tela, para destros e canhotos (e volta ao soltar), e ao atirar ela dá um coice na mão: vai para trás e inclina o cano para cima no tiro e volta suave. Onde cada arma termina ao mirar está em `assets/scguns/gun_animations/aim/<arma>.json` (chave `position` em blocos, `[direita, cima, perto de você]` medido a partir do centro da tela, então `[0, 0, 0]` é o centro exato; `rotation` em graus; `enter` e `exit` em ticks) e o coice em `assets/scguns/gun_animations/shot/<arma>.json` (chaves `translation`, `rotation`, `rise` e `fall`), e um resource pack ou add-on pode trocar esses arquivos ou acrescentar o de uma arma nova com o mesmo caminho, como `assets/<namespace>/gun_animations/shot/<arma>.json`. Uma arma sem arquivo usa uma animação padrão. O empurrão de um tiro sai sempre do atirador para o alvo, igual para todas as pelotas (antes o alvo era empurrado para vários lados). Quem leva o tiro de outro jogador sofre o dano de uma flecha comum, sem essa queda.

## Receitas de mesa

As receitas de mesa do mod (a Bancada de Armas, o Projeto Antigo, o Cano de Pedra, os Seixos, os Punhados de Pólvora, a Pólvora e Bala e a Metralha) aparecem no livro de receitas do Minecraft quando o jogador pega os ingredientes delas. As armas são fabricadas na Bancada de Armas, e não passam pelo livro.

## Receitas de munição

- 1 pólvora = 6 Punhados de Pólvora, e 6 Punhados = 1 pólvora.
- 1 Punhado de Pólvora + 1 Seixos + 1 Papel = 2 Pólvora e Bala.

## O que ainda falta

- Os braços das armas.
- Os outros níveis de armas, mobs e os sons deles.

## Instalação

1. No launcher do Horizon, abra **Mods** e escolha **Adicionar do GitHub**.
2. Informe o endereço deste repositório.
3. Clique em **Compilar**.

Se o launcher der erro 404 ao baixar o SDK, use a variável de ambiente `HORIZON_SDK_BASE=https://horizon-mirror.nikitagrimm.de`.

O mod é fixado em uma versão específica do jogo (Nightly 2026-11-20), no arquivo `horizon-mod.toml`:

- Horizon: `0a875da91dbb0fdcb7ba8c42c11341aa229af51a`
- Mixins: `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`

## Créditos e licença

Port do Scorched Guns 2, de Ribs498 e equipe (feito com a permissão deles), baseado no Gun Mod de MrCrayfish.

Este port é licenciado sob a **GNU GPL versão 3** (texto completo no arquivo [LICENSE](LICENSE)), a mesma licença do mod original.

Sons CC0. Texturas e modelos pertencem aos autores originais.

## Histórico de versões

O que mudou em cada versão está no [CHANGELOG.md](CHANGELOG.md).

## Dados das armas (para add-ons e datapacks)

Os números de cada arma não estão mais no código: ficam em arquivos JSON. Uma arma nova é um item mais dois grupos de arquivos com o **mesmo nome do item** (`musket.json` vale para o item `scguns:musket`).

**Servidor** — `data/<namespace>/guns/<arma>.json`, lido a cada `/reload` (um datapack pode trocar ou acrescentar). Todo campo é opcional:

```json
{
  "ammo": "scguns:powder_and_ball",
  "damage": 12.0,
  "wear": 1,
  "rate": 6,
  "magazine": 1,
  "reload": 50,
  "pellets": 1,
  "spread": 0.0,
  "speed": 7.0,
  "life": 40,
  "falloff": { "start": 35.0, "end": 81.25, "min": 0.75 },
  "sounds": {
    "fire": "scguns:item.blackpowder.fire",
    "fire_volume": 2.0,
    "reload": [
      [1.5, "scguns:item.rack.rack"],
      [2.125, "scguns:item.gun_sounds.metal"],
      [3.3333, "scguns:item.rack.rack", 0.8, 1.0]
    ],
    "shot": [[0.2083, "scguns:item.gun_sounds.metal"]]
  },
  "particles": [
    { "type": "scguns:muzzle_flash" },
    { "type": "scguns:muzzle_flash", "offset": [0, 0, -0.08] },
    { "type": "scguns:muzzle_flash", "offset": [0, 0, -0.16] },
    { "type": "scguns:gun_smoke", "count": 12, "spread": 0.2, "speed": 0.03, "delay": 5 }
  ],
  "muzzle": [0.26, -0.03, 0.55]
}
```
`ammo` é o item de munição; `damage` o dano total do tiro (dividido entre as pelotas); `wear` a durabilidade gasta por tiro; `rate` o intervalo entre tiros do mesmo carregador, `magazine` quantos tiros ele leva e `reload` o tempo da recarga (tudo em ticks); `pellets` quantas balas saem e `spread` o cone delas em graus; `speed` a velocidade da bala (blocos por tick) e `life` quanto ela dura (ticks); `heavy` se quebra também os blocos da tag `scguns:bullet_heavy_only` (camas, composteira); `shield` o que um tiro bloqueado faz com o escudo (`wear` de durabilidade, padrão 5, e `disable_chance` de 0 a 1 de pô-lo em recarga por 5 s); `gravity` quanto ela cai (blocos por tick a cada tick, padrão 0); `falloff` é a queda do dano com a distância (inteiro até `start` blocos, cai em curva até `end`, onde fica com `min` do dano; sem ele não há queda).

**Sons** — o bloco `sounds` do arquivo da arma, todo opcional. `fire` é o som do tiro (sem ele vale `scguns:item.blackpowder.fire`) e `fire_volume` o volume dele (padrão 1, até 4): no jogo o alcance de um som é 16 blocos vezes o volume e ele enfraquece em linha reta até sumir nesse limite, então com volume 1 o tiro chega mudo aos 16 blocos, e com 2 chega até 32 e aos 16 ainda toca pela metade. `reload` e `shot` são listas de `[segundos, som]` e, se quiser, `volume` e `tom` no fim (o padrão é 1 e 1; o volume vai até 4 e o tom de 0,5 a 2): os de `reload` tocam durante a recarga, contados do começo dela, e os de `shot` tocam logo depois do tiro. Um som marcado depois do fim da recarga não toca, uma recarga cancelada não toca os que faltam, e os segundos não acompanham se você mudar o `reload` da arma. Uma arma sem sons de recarga mantém os dois sons provisórios do jogo (o de começar e o de terminar). Um nome inválido (só vale minúscula, número e `_ . : / -`) ou um item mal formado de uma lista é ignorado, e o resto continua.

**Como acrescentar um som** — (1) ponha o `.ogg` em `assets/<namespace>/sounds/`; (2) registre uma linha no `assets/<namespace>/sounds.json`, porque o Minecraft só toca o que está nesse arquivo: `"item.minha_arma.fire": { "subtitle": "subtitle.minha_arma.fire", "sounds": [{ "name": "<namespace>:item/minha_arma/fire" }] }` (a legenda é opcional, e o texto dela vai nos arquivos de idioma); (3) escreva `<namespace>:item.minha_arma.fire` no `sounds` da arma. Os 6 sons do mod (`item.blackpowder.fire`, `item.gun_rustle.gun_rustle`, `item.slap.slap`, `item.rack.rack`, `item.rusty_gnat.copper_jam` e `item.gun_sounds.metal`) já estão registrados: uma arma nova que use só eles precisa apenas do passo 3. Os sons são tocados pelo servidor, então quem estiver perto também os ouve.

**Clarão na arma** — em primeira pessoa o clarão é desenhado junto com a arma, pelo bloco `flash` do modelo (`gun_animations/model/<arma>.json`): `bone` (o osso que ele acompanha), `position` (o centro, no espaço do modelo), `size` (1.0 = 16 unidades da geometria original) e `sprite` (opcional, em `textures/item/`). A partícula de clarão continua para quem vê de fora.

**Braços** — o bloco `arms` do modelo liga os ossos `left_arm` e `right_arm` ao braço (com a skin) do jogador; o valor é o pivô do osso na geometria original, com o X invertido. A pose de repouso é o clipe `idle`. As cinco armas têm.

**Pose em terceira pessoa** — `"pose": "point"` no modelo (`gun_animations/model/`) faz o braço apontar, esticado; sem isso vale o `arm_pose` do item.

**Mobs** — esqueletos, zumbis e pillagers (também os de outros mods) de mãos vazias pegam uma arma caída e atiram com ela; a arma volta ao chão quando morrem. Armados com outra coisa, não pegam.

**Partículas** — o bloco `particles` do arquivo da arma, todo opcional: uma lista de rajadas que saem a cada tiro, à frente do atirador, e o servidor as manda a quem estiver perto. Cada rajada tem `type` (o tipo de partícula), `count` (quantas, de 1 a 64, padrão 1), `spread` (o quanto se espalham, em blocos, de 0 a 4, padrão 0), `speed` (de 0 a 2, padrão 0), `delay` (quantos ticks depois do tiro a rajada sai, de 0 a 100, padrão 0), `ring` (raio de um anel horizontal em volta do cano, de 0 a 4; 0 é uma rajada comum) e `offset` (um deslocamento só dessa rajada, `[direita, cima, à frente]` como o `muzzle`, padrão nenhum). O `delay` deixa a fumaça sair depois do clarão, e o `offset` empilha camadas do clarão um pouco mais perto da câmera. O `muzzle` é um ajuste opcional do ponto de saída, `[direita, cima, à frente]` em blocos (de -4 a 4) no referencial do olhar: a flecha nasce no meio da mira, e o `muzzle` leva as partículas para a ponta do cano. Os valores das cinco armas foram calculados da geometria de cada uma. Os tipos vêm de uma lista fixa (`KNOWN` em `src/particles.rs`): o clarão e a fumaça do mod (`scguns:muzzle_flash` e `scguns:gun_smoke`) e, do Minecraft, `campfire_cosy_smoke`, `campfire_signal_smoke`, `smoke`, `large_smoke`, `flame`, `small_flame`, `poof`, `cloud` e `crit`. O jogo só resolve as partículas na hora do registro, antes de os dados das armas existirem, por isso um tipo que não está na lista é ignorado. Para acrescentar um tipo, ponha o nome nessa lista; se for um tipo próprio do mod, crie também o `assets/<namespace>/particles/<nome>.json` (veja o `muzzle_flash.json` e o `gun_smoke.json`: as `textures`, que ficam em `textures/particle/`, e o bloco `horizon:behaviour`, com a vida, o tamanho, a transparência, a velocidade e a animação). Atenção: um nome que não existe faz o jogo recusar o registro de **todas** as partículas. As partículas próprias do mod só aparecem para quem joga com o cliente do Horizon, e a luz delas é a do lugar, então à noite o clarão fica mais escuro.

**Cliente** — `assets/<namespace>/gun_animations/` (resource packs podem trocar). A arma só é reconhecida no cliente se tiver `aim/<arma>.json` ou `shot/<arma>.json`:
- `aim/<arma>.json`: `position`, `rotation`, `enter`, `exit`, `offhand_drop`, `zoom` (quanto o campo de visão fecha ao mirar; 1 não muda nada) e `hold` (a pose de repouso: o quanto a arma com modelo em ossos fica deslocada da posição padrão da mão quando não se mira, em blocos [direita, cima, perto de você]; some enquanto se mira, com a mão esquerda o lado vira, e sem o campo vale [-0,29, 0,25, 0,14], medido no original).
- `shot/<arma>.json`: `translation`, `rotation`, `rise`, `fall` (o coice da arma na mão) e `camera_up` e `camera_side` (o recuo da câmera, em graus).

**Modelo em ossos e animações** (Pistola de Pederneira, Mosquete, Canhão de Mão, Bacamarte e Duplete): `gun_animations/model/<arma>.json` traz os ossos (`name`, `parent`, `pivot`, `cubes`) `geo_scale` (quanto vale uma unidade da geometria original no modelo) e `rotation_signs` (os sinais que levam as rotações X, Y e Z dos clipes aos graus do desenho; o original inverte X e Y, então o padrão é `[-1, -1, 1]`), e `gun_animations/clip/<arma>.json` os clipes `shoot`, `aim_shoot`, `draw` e `reload`, com os quadros-chave `[tempo em segundos, x, y, z, 1 se a curva é suave]` de cada osso (`rotation` em graus, `position` e `scale`), com os valores do arquivo original. O tiro toca `shoot` (ou `aim_shoot` mirando) no lugar do coice genérico, a recarga toca `reload` com a duração da recarga da arma, e trocar para a arma toca `draw`. A bola de munição (o osso `ball`, mais o `ball2` no Duplete) tem o seu cubo no modelo das cinco armas: fica escondida dentro do corpo da arma e só aparece quando o clipe de recarga a move e a escala para fora. Uma arma que ainda não tem clipe de tiro continua ganhando o coice genérico definido em `gun_animations/shot/<arma>.json`: ele existe de propósito, para quem cria uma arma nova poder testá-la sem que a falta de recuo faça parecer que o código quebrou. O `display` do modelo só precisa de `firstperson_righthand` (a escala da arma na mão): o motor não lê os outros campos de `display`, e a mão esquerda usa o mesmo, com o lado invertido.

