# Scorched Guns para Horizon

Port do **Scorched Guns 2** (Ribs498 e equipe) para o **Horizon** (Minecraft Rust Edition, Minecraft 26.3).

**Versão 0.4.1 — nível Antigo, ainda sem tiro.**

## O que já funciona

- **Itens:** Projeto Antigo, Cano de Pedra, Seixos, Punhado de Pólvora (ainda não testado), Pólvora e Bala e Metralha.
- **Armas (modelo 3D e pose de braço):** Mosquete, Pistola de Pederneira, Canhão de Mão, Bacamarte e Duplete.
- **Bancada de Armas:** bloco com tela própria, 12 espaços e as receitas das 5 armas. Ela vira de frente para quem a coloca. Ao retirar a arma, gasta um de cada ingrediente (o Projeto Antigo fica).
- **Projeto Antigo:** clique direito abre um menu com uma receita por página, com Anterior e Próxima. "Definir receita" grava a receita escolhida no próprio item. O visual ainda não é o do mod original.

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
