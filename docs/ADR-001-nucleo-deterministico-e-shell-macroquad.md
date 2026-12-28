# ADR-001: Núcleo de Simulação Determinístico + Shell Fino macroquad

- **Status:** Aceito (2026-12-11). Substitui a decisão anterior de
  Bevy + Avian2D + bevy-tnua + bevy_ecs_ldtk, registrada no Drive.
- **Escopo:** Arquitetura de código do jogo inteiro.

---

## Contexto

A decisão original (2026-12-09) adotava Bevy (ECS) com Avian2D para física,
bevy-tnua como controlador de personagem e LDtk via bevy_ecs_ldtk para
fases, justificada em parte pela fluidez de desenvolvimento com o
Antigravity (`agy`). Três fatos mudaram ou foram verificados em 2026-12-11:

1. O desenvolvimento passa a ser conduzido pela Blau, neste terminal
   (4 vCPU, 8 GB de RAM, sem display nativo). Build limpo de Bevy e link
   Wasm com LTO são lentos e pesados nessa máquina, e o bundle final fica
   na casa de 5–15 MB mesmo otimizado — peso morto para um jogo de
   ~10 minutos em rabisco de caderno.
2. Bevy, Avian, Tnua e bevy_ecs_ldtk andam em lockstep de versão: cada um
   só suporta um minor específico do Bevy, que quebra API a cada ~3 meses.
   São quatro relógios de breaking change para um jogo pequeno.
3. O LDtk não tem camada de desenho livre de polígonos (os tipos são
   IntGrid, Entities, Tiles e AutoLayer). A camada `Collision_Slopes`
   prevista na SPEC-002 original não existe no editor; rampas curvas e
   half-pipe — o coração do jogo — teriam de ser encodadas contra a
   ferramenta. Além disso, o Tnua é um controlador que busca
   velocidade-alvo, o que briga com a conservação de momento em descida;
   a spec original já previa um remendo de impulso tangencial externo
   caso ele fosse rígido demais. Quando o ADR nasce com plano B contra a
   lib escolhida, a lib está errada.

## Decisão

1. **Duas crates, uma fronteira dura:**
   * **`fera-core`** — simulação pura e determinística, sem nenhuma
     dependência de engine, janela ou relógio de parede. Física cinemática
     própria sobre polilinhas de segmentos (`SPEC-001`, `SPEC-002`),
     timestep fixo, entrada apenas via `IntentState`, saída como estado
     do mundo + eventos (som, partículas, dano). Testável headless:
     replay de sequências de input, altura de pulo, ganho de velocidade
     em rampa, anti-tunneling, regras de `BallSpawner` e corações.
   * **`fera-app`** — shell fino com **macroquad**: janela, renderização
     2D, áudio, leitura de teclado/touch e gamepad (crate `gamepads`),
     HUD e overlay touch. Compila em segundos, Wasm pequeno, touch nativo,
     APK via `cargo-quad-apk` no marco M6.
2. **Nenhuma física de terceiros.** Pedro é uma cápsula deslizando sobre
   segmentos com gravidade tangencial; a bola é um círculo contra
   segmentos; cones e zagueiros são corpos simples e roteirizados.
   Uma única autoridade física: o `fera-core`.
3. **Fases em formato de texto próprio** (polilinhas + entidades,
   `SPEC-002`), diffável no Git, com editor de pontos dentro do próprio
   jogo a partir do M3. Sem LDtk.
4. **Se o shell não servir um dia** (macroquad parar de ser mantido, por
   exemplo), o `fera-core` migra para outro shell — Bevy, Godot ou outro —
   sem perder o jogo. A aposta fica no núcleo, não na engine.

## Alternativas Consideradas e Rejeitadas

* **Bevy + Avian2D + Tnua + LDtk (decisão anterior):** rejeitada pelos
  motivos do contexto — custo de build nesta máquina, lockstep de versões,
  ausência de polígonos livres no LDtk e atrito do Tnua com embalo.
* **Godot 4:** excelente para sensação de plataforma e exportação, mas fora
  do ecossistema Rust/Cargo da fábrica, com cenas em formato próprio e
  iteração centrada em editor gráfico — o oposto do fluxo em terminal.
* **TypeScript + Canvas/Phaser:** iteração web rapidíssima, mas abandona a
  identidade Rust da fábrica e o núcleo testável em `cargo test`; desktop
  e APK virariam wrappers. Fica como plano C se o Wasm em Rust decepcionar.
* **Física escrita do zero sobre grade de tiles:** rejeitada — grade
  quantiza a curva e mata o embalo. Polilinha é o formato certo.

## Consequências e Árvore de Decisão para a Natasha

* **Positivas:** build de segundos, testes de física em `cargo test` sem
  GPU, bundle Wasm pequeno, uma só autoridade física, fases legíveis em
  diff. A Blau prova a física no terminal; a sensação é validada em
  playtest humano sobre o build Wasm.
* **Atenções / dívida controlada:**
  * macroquad é uma lib pequena; se faltar um recurso (shader específico,
    texto avançado), a ordem é: contornar no shell → contribuir/forkar →
    trocar o shell mantendo o core. Nunca contaminar o core com tipos do
    shell para "resolver rápido".
  * Determinismo exige disciplina: nada de `HashMap` com iteração
    dependente de hash na simulação, nada de relógio de parede, timestep
    fixo com acumulador no shell e interpolação só na renderização.
  * Se o spike M1 mostrar que a cápsula sobre segmentos trava em vértices
    ou perde embalo de forma não corrigível com snap e projeção tangencial,
    a árvore é: ajustar snap/ângulos primeiro; depois testar sensor de chão
    duplo; só então reabrir este ADR.

## Referência Fancy Pants (2026-12-12)

Não há código aberto oficial do Fancy Pants Adventures para transpor:
os projetos encontrados são recompilações/clones sem assets, e o
original é Flash proprietário. Transpomos os princípios públicos da
mecânica: aceleração e desaceleração graduais com derrapagem,
momento conservado em curvas e descidas, carrinho que acelera na
rampa, escalada de parede segurando o pulo e animação que lê a
física (inclinação na rampa, squash/stretch, rastro de velocidade).

## Referências open source de estudo (2026-12-28)

Material de estudo para agregar valor, **sem mudar a linha de
desenvolvimento** deste ADR (núcleo próprio determinístico + shell
macroquad). Nenhum clone aberto junta as duas marcas do Fancy
Pants — estética de rabisco de caderno e física de momento em
curvas —, mas projetos abertos resolvem metades da fórmula:

- **Open Surge** (C/Allegro, GPLv3, opensurge2d.org): a referência
  forte. Física 360° completa — rampas, loops, aceleração por
  gravidade em declive. Serve para estudar o *modelo* de colisão
  em superfícies curvas e a conversão de inclinação em velocidade,
  candidato a inspirar as fases com curvas de verdade no nosso
  core. Estuda-se o modelo, não se importa o código em C.
- **Canabalt (`canabalt-hf`)** (HaxeFlixel): mesma era Flash;
  útil para calibrar arco de salto, aceleração e resposta de
  controles. É runner automático, sem exploração nem rampas —
  ganho marginal.
- **Teeworlds / DDNet** (C++): inércia, gancho e controle aéreo
  em parkour; outro jogo, pouco transferível para rampa e curva.
- **ROTA** (Godot/GDScript): plataforma de arte vetorial limpa
  com rotação/gravidade; ritmo de quebra-cabeça. Nosso rabisco de
  caderno já é procedural no shell — referência apenas estética.
- **Emulação/preservação**: repositórios que rodam o Fancy Pants
  original via Ruffle ou recompilação exigem os arquivos
  proprietários do jogo; servem para preservação e execução, não
  como base de código.

Nota sobre a fonte desta lista: a coletânea original sugeria
aplicar as referências sobre Bevy (`bevy-tnua` + Avian/Rapier).
Isso **não se aplica** a este projeto: Bevy + física de terceiros
foi avaliado e rejeitado neste ADR (três autoridades físicas em
conflito e lockstep de versões). Os dois gargalos que a coletânea
apontava — *ground snapping* em descida e projeção da gravidade
na tangente do terreno — já estão resolvidos no `fera-core`
(snap ao chão e gravidade tangencial, com testes de regressão em
timing humano).

## Decisões da avaliação das referências (2026-12-28)

Avaliação verificada nas fontes (relatório completo em bancada:
`review/refs-avaliacao-2026-12-28.md`), com o destino de cada
item decidido por Lumen. Registro:

**Aceito e incluído agora**

- **Modelo de tropeço do Canabalt**: tropeçar custa velocidade
  uma única vez e o item sai do caminho. Aplicado no cone
  (ticket #66): tropeço correndo tomba o cone junto do freio
  único de ×0,35 — a constante à qual já tínhamos chegado por
  playtest; o Canabalt perde ~30% no tropeço, convergência
  independente. Antes, o cone ficava de pé e o freio reaplicava
  a cada tick no raio de contato (micro-tropeços contínuos).

**Aceito para calibrar (próxima frente de sensação)**

- **Fator de rampa desacoplado da gravidade** (modelo
  Sonic/Open Surge): hoje `ground_move` projeta a gravidade do
  pulo (1800) na tangente; um fator de rampa nomeado próprio
  permitiria calibrar o embalo em descida sem tocar no pulo.
- **Aceleração em faixas decrescentes** (Canabalt): hoje a
  aceleração de corrida é constante até `V_BASE` com corte seco.

**Aceito para as fases com curvas (quando elas entrarem)**

- **Normal suavizada entre segmentos** (Open Surge mede ângulo
  por sensores): a nossa normal anda em degraus por vértice; a
  preservação de módulo em vértice côncavo é remendo disso.
- **Adesão por velocidade** (sticky do modelo Sonic): a
  histerese de contato do ticket #58 é a semente.
- **Duas sondas de chão** nos cantos (padrão que o DDNet também
  usa, mesmo sobre grade de tiles).

**Aproveitado como método**

- **Pulo parametrizado por altura/tempo** (ROTA): registrar os
  equivalentes dos nossos números (680/1800 ≈ 128 px de altura,
  ápice ≈ 0,38 s) na calibração, em vez de constantes nuas.

**Descartado, com motivo**

- Código literal de qualquer referência: estuda-se o modelo,
  reimplementa-se no core (licenças e arquiteturas distintas).
- Máscara de colisão por pixel e bricks do Open Surge: nosso
  terreno é polilinha analítica, estritamente melhor aqui.
- Tiles e gancho do DDNet: outro jogo; só o padrão das sondas
  foi aproveitado.
- Gravidade em giros de 90° do ROTA: nosso `ground_normal`
  contínuo já é a generalização melhor.
- Pipeline Inkscape→sprite do ROTA: nossa arte é procedural no
  shell.
- Bevy/Tnua/Rapier da coletânea: já rejeitado neste ADR.
