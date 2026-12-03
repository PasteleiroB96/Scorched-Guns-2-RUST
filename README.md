# Scorched Guns para Horizon

Port do **Scorched Guns 2** (Ribs498 e equipe) para o **Horizon** (Minecraft Rust Edition, Minecraft 26.3).

**Versão 0.4.3 — nível Antigo, ainda sem tiro.**

## O que já funciona

- **Itens:** Projeto Antigo, Cano de Pedra, Seixos, Punhado de Pólvora, Pólvora e Bala e Metralha.
- **Armas (modelo 3D e pose de braço):** Mosquete, Pistola de Pederneira, Canhão de Mão, Bacamarte e Duplete.
- **Bancada de Armas:** bloco com tela própria, 12 espaços e as receitas das 5 armas. Ela vira de frente para quem a coloca. Ao retirar a arma, gasta um de cada ingrediente (o Projeto Antigo fica).
- **Projeto Antigo:** clique direito abre um menu com uma receita por página, com Anterior e Próxima. "Definir receita" grava a receita escolhida no próprio item, sem apagar outros dados que ele guarde. O visual ainda não é o do mod original.

## Receitas de munição

- 1 pólvora = 6 Punhados de Pólvora, e 6 Punhados = 1 pólvora.
- 1 Punhado de Pólvora + 1 Seixos + 1 Papel = 2 Pólvora e Bala.

## O que ainda falta

- Tiro, munição, recarga, som e animações das armas.
- Tela original do Projeto Antigo.
- Os outros níveis de armas, mobs e o pacote de sons.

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

- **0.4.3:** Modo Criativo: "Definir receita" não cria mais um Projeto Antigo duplicado (grava direto no espaço do inventário).
- **0.4.2:** Pólvora e Bala agora usa Punhado de Pólvora (como no original); receita de 6 Punhados em 1 pólvora; Shift+clique manda o Projeto Antigo para o espaço dele na bancada; "Definir receita" preserva os outros dados do item.
- **0.4.1:** Bancada de Armas, Projeto Antigo, munição e as 5 armas do nível Antigo.
