# Ziken TVCG

![Ziken TVCG](assets/brand/ziken-impacto-light.svg)

O portal e o assistente usam o nome **Ziken**. Consulte a [identidade visual](DESIGN.md) para os arquivos da marca e as regras de layout. O pacote Cargo se chama `ziken`. Identificadores de instalação, banco, domínio e serviços existentes permanecem compatíveis com a implantação anterior.

Assistente amplo de Pokémon em português: Pokédex, competitivo, TCG e notícias com fontes.

## Arquitetura

O projeto é uma única crate Dioxus 0.8 (alpha) em Rust, sem Laravel, React, Inertia, Vite, Tailwind, Node, Tauri ou WebView.

- **Web (fullstack Dioxus)**: `web` compila o cliente para WebAssembly e `server` executa o backend Axum gerado por `dioxus::serve` no mesmo binário.
- **Android (Dioxus Native)**: o mesmo código de UI usa `dioxus/native` (Blitz/Vello/WGPU/Winit), com `NativeActivity` em `android/MainActivity.kt`. Não há WebView.
- **Comunicação**: `src/api.rs` envia comandos para a server function `POST /api/rpc` (`src/rpc.rs`). No web fica na mesma origem; no Android usa `CLAUDEMON_API_URL`/`CLAUDEMON_PORTAL_URL`.
- **Banco**: PostgreSQL com as **37 tabelas originais, sequências, índices e constraints** do backend anterior, incluindo `pgvector` (`vector(768)` em `document_chunks` com índice HNSW) e `pg_trgm`. O schema completo está em `database/schema.sql`; em banco vazio ele é aplicado inteiro e, em banco existente, só recebe DDL aditiva idempotente: a tabela `grading_reports` (laudos e certificados do Ziken Grade) a coluna `card_sets.abbreviation` (sigla oficial da coleção sincronizada do TCGdex para o reconhecimento do Grade), a coluna indexada `cards.dex_ids` (números nacionais da Pokédex), além das cinco tabelas de `database/hub.sql`, sem remover nem reescrever dados originais.
- **IA e RAG**: chat com **Cloudflare Workers AI**, embeddings de 768 dimensões, indexação de notícias publicadas, Pokédex, cartas e competitivo em `documents`/`document_chunks`, busca vetorial + textual e ferramentas tipadas com citações.
- **Arquivos estáticos**: CSS e marca são embutidos pelo pipeline de assets do Dioxus (`assets/`).

## Funcionalidades

- Portal responsivo em Dioxus com Cartas e Pokédex, Loja, Grade centralizado, VideoGame (Times, Competitivo e Batalha), Notícias, Chat e conta. Minha conta abre o Treinador. A busca global continua em `/buscar`.
- Contas com cadastro, login, logout e perfil. Senhas usam bcrypt compatível com os hashes antigos (`$2y$`); sessões ficam na tabela `sessions`.
- Times privados com até seis Pokémon, validação de EVs/IVs, cláusula de espécie/item, banlist por formato, link público somente leitura, análise de fraquezas/cobertura/tiers de velocidade e calculadora de dano determinística.
- Notícias por fontes RSS/Atom com deduplicação, sanitização, manchetes automáticas de duas fontes e fila de revisão para as demais.
- Sincronizações com PokéAPI, TCGdex (TCG e Pocket) e Smogon, além de `rag:index` e `news:source:add`.
- Conversa em `/conversa` e no painel lateral. A conta dá acesso ao histórico privado, inclusive por links existentes `/?conversation=id`. O assistente usa ferramentas e RAG com citações. A galeria leva a carta selecionada para a conversa.
- Aplicativo Android nativo gerado no workflow `.github/workflows/android.yml` (APK como artefato).
- **Grade** em `/grade`. Uma foto de frente identifica a carta no catálogo local e mostra nota provisória e preço de referência quando disponíveis. A avaliação completa reutiliza a frente e pede verso e quatro lados. Um print de resumo inicia o fluxo de videogame, que aceita até quatro imagens.
- **Cartas** em `/cartas` com carrossel de uma coleção em destaque, catálogo TCG e Pocket e filtro por número nacional da Pokédex. O filtro usa os números nacionais fornecidos em `dexId` pelo TCGdex e gravados na sincronização de TCG e Pocket. A cobertura é parcial enquanto a sincronização preenche o catálogo anterior e para cartas cuja fonte nunca informou o vínculo. Uma leitura sem vínculo preserva os números sincronizados anteriormente. `/galeria` e `/pokedex` encaminham para Cartas.
- **Treinador** em `/treinador` com formação, laudos, preços, perfil e atalhos. `/painel` encaminha para Treinador.
- **Fichas da Pokédex** com dados de Pokémon GO, busca de golpes, arte shiny, cartas relacionadas, capas alternativas e ampliação.
- **Competitivo** com montador por posição, times, análise, estatísticas e arena de dois jogadores em `/batalha`.
- **Loja** em `/buy` para reservar cartas TCG físicas e acompanhar pedidos. Pagamento e envio são combinados com o vendedor. O inventário atual registra exclusivamente cartas. A vitrine e reserva de jogos dependem de um modelo comercial próprio.
- O Início destaca o Grade.
- **Chat** com transmissão incremental das respostas e links visuais para fichas e cartas locais.

### Operação do Grade e do catálogo

O servidor e o worker aplicam as tabelas aditivas de `database/hub.sql` no início. A observação válida fica vinculada à assinatura da imagem normalizada, com versões independentes para prévia e laudo. A mesma entrada na mesma etapa reutiliza a nota e evita outra chamada de visão após o primeiro resultado. A cotação pode mudar independentemente da nota. Não há garantia de aumento por limpeza, pois o registro pode mostrar outros defeitos ou reflexos. A repetição não mede precisão física. Não há validação pericial de autenticidade ou dos ângulos.

Na tela do resultado, a ampliação e o filtro de contraste usam as fotos selecionadas. As fotos não ficam salvas no servidor. O laudo virtual ZKN de 0 a 10 inclui centralização, cantos, bordas, superfície, limitações e defeitos. O certificado público não listado usa a arte do catálogo. A inspeção assistida por IA não equivale a uma análise instrumental.

O worker `schedule:work` atualiza a cada hora os feeds de PokéBlast News e Pokémon GO Hub. Publica os títulos e links das cinco primeiras entradas elegíveis por fonte entre as cinco mais recentes do feed. Artigos já existentes conservam a moderação. O comando `dex:sync` e o worker atualizam o complemento da Pokédex quando os dados têm mais de 24 h. A origem dos atributos e golpes para a forma normal é a PoGo API. Os tipos, poder, precisão e categorias dos golpes vêm do CSV de movimentos da PokéAPI. A ausência de dados complementares não impede a consulta ao catálogo base.

### Arena e loja

Na arena, cada jogador escolhe um time próprio salvo. O primeiro compartilha o código da sala com o segundo. As escolhas são privadas até o fechamento do turno. A arena resolve trocas, defesa e dano simultâneo com o calculador do Ziken, em até 60 turnos. Não simula todos os efeitos e formatos dos jogos. O código também permite retomar a partida. Após um minuto de espera, toque em Atualizar para continuar acompanhando. A sala expira em 24 horas sem jogadas.

Na Loja, o administrador cadastra uma unidade física por vez com título, preço em centavos de real e códigos TCG existentes em ordem de abertura. Para montar pacotes personalizados, cadastre cartas avulsas. Os pacotes interativos já devem estar separados fisicamente. Use apenas títulos que identifiquem a oferta sem revelar surpresas. Cada cliente pode manter uma reserva em aberto e selecionar até 30 cartas avulsas por pedido. Não há sorteio, entrega automática, cobrança ou autorização de cartão.

O vendedor consulta o e-mail da conta nos pedidos reservados e combina pagamento, frete e endereço fora da loja. Depois do envio físico marca o pedido como enviado. Somente o administrador cancela reservas. Produtos fechados voltam ao estoque. Pacotes revelados exigem conferência física e novo cadastro. A exclusão da conta desvincula o pedido, sem liberar o estoque automaticamente. Antes de reverter o código, confira as reservas pendentes para não perder o acompanhamento. Preserve as tabelas.

## Desenvolvimento

Requer Rust >= 1.99, PostgreSQL com extensões `vector` e `pg_trgm`, o CLI Dioxus 0.8.0-alpha.4 (`dx`) e o alvo `wasm32-unknown-unknown`.

```sh
# PostgreSQL com pgvector (ou use seu servidor local)
docker run -d --name claudemon-db -p 5432:5432 \
  -e POSTGRES_PASSWORD=password -e POSTGRES_DB=claudemon \
  pgvector/pgvector:pg18

cp .env.example .env
# Ajuste DATABASE_URL, APP_KEY e CLOUDFLARE_* no .env

rustup target add wasm32-unknown-unknown
# Baixe o CLI Dioxus 0.8.0-alpha.4 em ~/.local/bin
curl -fsSL -o /tmp/dx.tar.gz https://github.com/DioxusLabs/dioxus/releases/download/v0.8.0-alpha.4/dx-x86_64-unknown-linux-gnu.tar.gz
mkdir -p ~/.local/bin && tar -xzf /tmp/dx.tar.gz -C ~/.local/bin

# Cria o schema se o banco estiver vazio e aplica os acréscimos em banco existente
cargo run --features server -- migrate

scripts/build-web.sh
DIOXUS_PUBLIC_PATH="$PWD/public" cargo run --features server
```

O servidor escuta por padrão em `127.0.0.1:8080`; ajuste com `IP` e `PORT`. Em produção, coloque o binário ao lado de `public/` (ou defina `DIOXUS_PUBLIC_PATH`).

Comandos de manutenção:

```sh
cargo run --features server -- pokemon:sync
cargo run --features server -- cards:sync all
cargo run --features server -- competitive:sync 2024-01 gen9ou 1825
cargo run --features server -- news:source:add "Fonte" https://exemplo.com/feed.xml --site-url https://exemplo.com
cargo run --features server -- dex:sync
cargo run --features server -- news:sync
cargo run --features server -- rag:index
cargo run --features server -- user:admin voce@exemplo.com
```

## IA e variáveis de ambiente

O chat e os embeddings usam Cloudflare Workers AI:

| Variável | Uso |
|---|---|
| `CLOUDFLARE_ACCOUNT_ID` | Conta Cloudflare |
| `CLOUDFLARE_API_TOKEN` | Token com permissão Workers AI |
| `CLOUDFLARE_AI_MODEL` | Modelo de chat (padrão `@cf/meta/llama-3.3-70b-instruct-fp8-fast`) |
| `CLOUDFLARE_AI_VISION_MODEL` | Modelo com visão do Ziken Grade (padrão `@cf/meta/llama-4-scout-17b-16e-instruct`) |
| `CLOUDFLARE_AI_EMBEDDING_MODEL` | Modelo de embeddings (padrão `@cf/baai/bge-base-en-v1.5`, 768 dimensões) |
| `AI_CHAT_TIMEOUT` | Timeout em segundos (padrão 30) |

## Testes e qualidade

```sh
scripts/verify.sh
```

O `verify` roda fmt, clippy (servidor e wasm), testes com `--features server` e `scripts/build-web.sh`. Os testes de integração precisam de `DATABASE_URL` apontando para um PostgreSQL com pgvector; a CI sobe `pgvector/pgvector:pg18`. `cargo audit` roda na CI.

A CI do GitHub roda em `ubuntu-latest` com PostgreSQL/pgvector em service container. O deploy de produção é feito pelo Gitea Actions em `.gitea/workflows/deploy.yml` no runner Gitea com label `claudemon`. Detalhes em [Pipeline de qualidade](.claude/docs/quality-pipeline.md) e [Deploy](.claude/docs/deployment.md).

## Aplicativo Android (Dioxus Native)

O app usa o renderer nativo (`dioxus/native`, Blitz/Vello/WGPU/Winit) e `NativeActivity`. O backend continua no servidor Dioxus/PostgreSQL.

```sh
export ANDROID_HOME=/caminho/android-sdk
export NDK_HOME=$ANDROID_HOME/ndk/27.1.12297006
export JAVA_HOME=/caminho/jdk21
export CLAUDEMON_PORTAL_URL=https://seu-dominio.example
# padrão do script: aarch64-linux-android (celulares arm64)
# para emulador x86_64: ANDROID_TARGET=x86_64-linux-android
rustup target add aarch64-linux-android
scripts/build-android.sh   # gera dist/ziken.apk
```

Para desenvolvimento no emulador use `CLAUDEMON_PORTAL_URL=http://10.0.2.2:8000`.

## Capturas

As telas estão em `docs/screenshots/`:

| Tela | Arquivo |
|---|---|
| Home (desktop) | [`docs/screenshots/home.png`](docs/screenshots/home.png) |
| Pokédex | [`docs/screenshots/pokedex.png`](docs/screenshots/pokedex.png) |
| Detalhe de Pokémon | [`docs/screenshots/pokedex-detail.png`](docs/screenshots/pokedex-detail.png) |
| Cartas e preços | [`docs/screenshots/cards.png`](docs/screenshots/cards.png) |
| Detalhe de carta e histórico | [`docs/screenshots/card-detail.png`](docs/screenshots/card-detail.png) |
| Busca global | [`docs/screenshots/search.png`](docs/screenshots/search.png) |
| Notícias | [`docs/screenshots/news.png`](docs/screenshots/news.png) |
| Competitivo | [`docs/screenshots/competitive-index.png`](docs/screenshots/competitive-index.png) |
| Detalhe competitivo | [`docs/screenshots/competitive-detail.png`](docs/screenshots/competitive-detail.png) |
| Análise de time | [`docs/screenshots/teams-analysis.png`](docs/screenshots/teams-analysis.png) |
| Formulário de time | [`docs/screenshots/team-form.png`](docs/screenshots/team-form.png) |
| Perfil | [`docs/screenshots/account-profile.png`](docs/screenshots/account-profile.png) |
| Moderação de notícias | [`docs/screenshots/admin-news.png`](docs/screenshots/admin-news.png) |
| Login | [`docs/screenshots/login.png`](docs/screenshots/login.png) |
| Mobile (390px) | [`docs/screenshots/mobile-home.png`](docs/screenshots/mobile-home.png), [`docs/screenshots/mobile-pokedex.png`](docs/screenshots/mobile-pokedex.png) |

## Deploy (Gitea Actions)

O deploy de produção roda no Gitea (`.gitea/workflows/deploy.yml`) no runner local com label `claudemon`, em push para `main` ou `workflow_dispatch`. O workflow atualiza `/opt/claudemon`, roda `scripts/build-web.sh`, instala o binário fullstack e chama `scripts/deploy-server.sh` com os secrets (`APP_KEY`, `DB_PASSWORD`, `CLOUDFLARE_ACCOUNT_ID`, `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_TUNNEL_TOKEN`). O script configura `/etc/claudemon/claudemon.env`, unidades systemd, backup diário e Cloudflare Tunnel; em banco existente o comando `migrate` aplica somente os acréscimos idempotentes.

## Operação

A instalação sobre um banco PostgreSQL existente preserva os dados: o app não roda migrations destrutivas nem altera tabelas existentes. Faça backup antes de atualizar; veja [Deploy e backups](.claude/docs/deployment.md). Publicação em lojas e assinatura do APK ficam fora do escopo atual.
