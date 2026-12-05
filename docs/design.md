# AnyConsole — design do shell

Direção escolhida pelo Juan em 05/12/2026: **"Destaque"**, um layout limpo, em paisagem, pensado primeiro pra controle e funcionando bem no toque.
Antes dele foram descartadas três direções mais conceituais (Phosphor, Label, Archive), por serem "viajadas" demais.

## Princípios

1. **Paisagem sempre.** O celular já fica de lado pra jogar; a biblioteca também. Uma tela, um eixo de leitura: o jogo em foco em cima, fileiras horizontais embaixo.
2. **Controle primeiro, toque junto.** Tudo é alcançável com D-pad e A/B. O foco é sempre visível (contorno + leve aumento). No toque, o primeiro toque seleciona e o segundo abre, igual ao A do controle.
3. **O jogo é o protagonista.** O que estiver em foco ocupa o topo da tela. A interface ao redor é grafite e discreta.
4. **Limpo.** Uma família tipográfica, uma cor de destaque, nada de gradiente decorativo (só o fade que dá leitura ao texto sobre a arte), nada de sombra.
5. **Identidade própria.** Não copia o dashboard de Xbox, PlayStation, Switch ou Steam: sem blades, sem tiles coloridos de sistema, sem ícones nem cores de marca.

## Tokens

Os tokens ficam em `shell/src/main/java/com/anyconsole/shell/ui/theme/`. Nenhuma tela usa cor, fonte ou raio solto.

### Cor

As cores vêm de uma **paleta** (`ui/theme/Palette.kt`). O usuário escolhe só quatro cores; o resto sai delas, pra que qualquer paleta continue coerente:

| Token | De onde vem | Grafite (padrão) | Uso |
|---|---|---|---|
| `background` | escolhida | `#101216` | fundo da tela |
| `surface` | escolhida ("Cartões") | `#171A20` | cartões, diálogos |
| `accent` | escolhida ("Destaque") | `#EEF0F4` | botão principal, contorno de foco, item ativo do trilho |
| `text` | escolhida | `#EEF0F4` | texto principal |
| `surfaceRaised` | `surface` + 3,5% de `text` | `#1F2127` | cartão em foco, campos |
| `line` | `surface` + 9% de `text` | `#2A2D33` | divisórias de 1 dp |
| `textSecondary` | `text` + 33% de `background` | `#A5A7AB` | texto de apoio |
| `textMuted` | `text` + 58% de `background` | `#6D6F73` | metadados, ícones inativos |
| `onAccent` | `background` ou `text`, o que tiver mais contraste com `accent`; preto/branco se nenhum chegar a 4,5:1 | `#101216` | texto sobre `accent` |
| `ghost` | `text` a 12% (20% pressionado) | | botão secundário |
| `danger` / `success` | fixos, mais escuros em paleta clara | `#FF6B6B` / `#4FD18B` | remover, erro / core pronto |

Os cinzas da Grafite eram levemente azulados à mão; derivados, ficam neutros (até 16 tons a menos de azul). A diferença é pequena e o ganho é que toda paleta segue a mesma regra.

A cor de destaque do produto **ainda não foi escolhida** (o Juan vai buscar referências). Enquanto isso a Grafite usa o próprio branco da interface. Trocar o padrão é mudar `Presets.Graphite`.

As capas que ainda não existem são geradas a partir do título: uma cor de uma paleta fixa de 8 tons escuros e dessaturados (escolhida pelo hash do título), com formas geométricas simples e o nome do console. Quando houver arte real, ela entra no mesmo lugar.

### Tipografia

Uma família só: **Manrope** (SIL OFL; licença em `assets/licenses/OFL-Manrope.txt`). Vai embutida em três pesos estáticos (`res/font/manrope_medium|bold|extrabold.ttf`), gerados da fonte variável com fontTools, porque o Compose não aplicava a variação de peso em fonte de recurso e tudo saía no peso mais fino. O Juan achou as quatro candidatas equivalentes; a Manrope ficou por ser compacta, o que ajuda em títulos longos de jogo.

| Estilo | Tamanho / peso | Uso |
|---|---|---|
| `display` | 34 sp / 800 | título do jogo em destaque |
| `title` | 22 sp / 800 | título de tela, estado vazio |
| `heading` | 15 sp / 700 | título de fileira |
| `body` | 14 sp / 500 | texto corrido |
| `label` | 13 sp / 700 | botões, nome no tile |
| `overline` | 11 sp / 700, espaçamento 1.2 sp, caixa alta | console · última vez |
| `caption` | 12 sp / 500 | metadados |

### Forma e espaço

- Raios: 8 dp (chips, botões), 12 dp (tiles e cartões), 16 dp (diálogos, painéis do overlay).
- Grade de 4 dp. Margem lateral do conteúdo: 24 dp depois do trilho de 72 dp.
- Contorno de foco: 2 dp em `accent`, afastado 3 dp do tile.

### Movimento

| O quê | Como |
|---|---|
| Foco em tile | escala 1.00 → 1.06, mola sem quique (`dampingRatio 1`, rigidez média); contorno aparece em 120 ms |
| Troca do destaque | cross-fade de 220 ms na arte e no texto |
| Troca de tela | fade de 180 ms |
| Pressionar | escala 0.96 enquanto pressionado |

Nada se mexe sozinho: sem carrossel automático nem animação em loop.

### Tom

Curto, direto e em segunda pessoa ("Seus jogos", "Adicione seu primeiro jogo"). Botões são verbos ("Jogar", "Adicionar jogo"). Erros dizem o que aconteceu e o que fazer. Strings em inglês por padrão, com tradução em `values-pt-rBR`.

## Telas

### Biblioteca (início)

```
┌────┬──────────────────────────────────────────────────────────┐
│ ▦  │  PS2 · JOGADO ONTEM                              21:40   │
│ ⌁  │  Lunar Drift                       (arte do jogo         │
│    │  ARMSX2                              ocupa o topo)       │
│ ＋ │  [ Jogar ]  [ Detalhes ]                                 │
│    │                                                          │
│    │  Jogados recentemente                                    │
│    │  [▣▣▣▣]  [▢▢▢]  [▢▢▢]  [▢▢▢]  [▢▢▢]  →                  │
│    │  PlayStation 2                                           │
└────┴──────────────────────────────────────────────────────────┘
```

- **Trilho** (72 dp): Jogos, Cores, Tema, e "Adicionar jogo" separado embaixo. O item ativo tem uma barra de 3 dp em `accent`.
- **Destaque**: mostra o jogo em foco (D-pad) ou o último tocado. Por padrão, o último jogado. Overline com console e "jogado há X", título grande, nome do core, botões **Jogar** e **Detalhes**.
- **Fileiras**: "Jogados recentemente" (se houver) e depois uma fileira por console, em ordem alfabética. Tiles em 16:9, de 176 × 99 dp.
- **Detalhes** (botão, ou Y no controle): diálogo com arquivo, console, core e **Remover da biblioteca**.
- **Controle:** a primeira tecla de direção leva o foco pro botão principal (Jogar/Continuar), não pro trilho. A fileira em foco sempre encosta no topo da lista, com o título dela à vista.
- **Adicionar jogo**: seletor de arquivos do sistema. O shell guarda a permissão persistente da URI e escolhe o core pela extensão (`library/CoreMatch`): o core que declara a extensão ganha do genérico (`*`). Se mais de um específico abrir o arquivo, pergunta qual usar. Se nenhum abrir, explica qual extensão faltou. Na hora de jogar, a escolha é refeita: se o core gravado foi desinstalado, ou era genérico e agora há um específico, o jogo abre no melhor candidato.

### Cores

Lista dos cores instalados em cartões largos: sigla do console, nome do core, versão, extensões aceitas e o estado ("Pronto"). Cada cartão tem **Informações do app**, que abre a tela do sistema, onde dá pra desinstalar. No fim, um cartão explicando o que é um core e por que ele é um app separado.

### Tema

Terceiro destino do trilho ("Tema", ícone de paleta de pintor). Uma lista vertical:

1. **Em uso**: cartão com a miniatura e o nome da paleta atual e as ações que valem pra ela: **Personalizar** (pronta: abre o editor com uma cópia), **Editar** e **Excluir** (do usuário) e **Voltar ao padrão** (quando não é a Grafite). Personalizar/Editar é o botão principal, que recebe o foco na primeira tecla do controle.
2. **Prontas**: Grafite, Meia-noite, Brasa, Musgo, Fliperama e Papel (a única clara). Cada cartão é uma miniatura da biblioteca pintada com a paleta: trilho, destaque com botões, um cartão em `surface` e a fileira de tiles com o primeiro em foco.
3. **Suas paletas**: "Nova paleta" (parte da paleta em uso) e as criadas pelo usuário.

Tocar num cartão (ou A) **aplica na hora**, no app inteiro: o resultado é a própria tela. Y num cartão abre o editor dele direto. Excluir pede confirmação; se a paleta excluída estava em uso, volta pra Grafite.

**Editor de paleta** (ocupa a área de conteúdo; voltar cancela):

- À esquerda: nome (vazio vira "Minha paleta N"), as quatro cores como bolinhas (Fundo, Cartões, Destaque, Texto; começa no Destaque) e, pra cor escolhida, barras de **matiz, saturação e brilho** e um campo **hex**. As barras funcionam com toque (tocar ou arrastar) e controle (esquerda/direita, segurar repete).
- À direita: **prévia** com texto de verdade (biblioteca em miniatura e um cartão de detalhes), aviso de leitura e **Salvar** / **Cancelar**.
- Os controles do editor ficam no tema em uso; só a prévia usa o rascunho. Assim uma paleta ruim nunca deixa o editor ilegível.
- **Leitura** (contraste WCAG): texto contra fundo e cartões abaixo de 3:1 **impede salvar** ("O texto não dá pra ler..."); entre 3 e 4,5:1 só avisa; destaque contra o fundo abaixo de 2:1 avisa que o contorno de foco vai sumir.

Guardado em `SharedPreferences` "theme" (id da paleta em uso + paletas do usuário em JSON, cores em hex). O fundo da janela acompanha a paleta, pra não piscar a Grafite atrás do recorte da câmera.

### Estados vazios

| Situação | Título | Ação |
|---|---|---|
| Nenhum core | "Instale seu primeiro core" + explicação de que cada emulador é um app à parte | **Procurar de novo** |
| Cores, mas nenhum jogo | "Adicione seu primeiro jogo" + extensões aceitas pelos cores instalados | **Adicionar jogo** |

No lugar da arte do destaque, o estado vazio mostra uma ilustração geométrica (três formas sobrepostas: cartucho, disco e portátil, só em contorno).

## Dentro do jogo (desenhado, ainda não implementado)

O input e a `GameActivity` são de outra sessão. Esta seção define só a aparência e o comportamento. O mockup está em [`docs/design/ingame.html`](design/ingame.html).

### Overlay de pausa

- **Como abre:** botão de menu do controle (`KEYCODE_BUTTON_MODE`), Start + Select juntos, gesto de voltar, ou a alça discreta no centro superior da tela (pílula de 40 × 6 dp a 30% de opacidade).
- **Layout:** o quadro do jogo encolhe pra uns 58% e desliza pra direita, escurecido a 60%, pra que dê pra ver onde parou. À esquerda, um painel de 320 dp em `surface` com:
  - título do jogo, console · core;
  - **Continuar** (foco inicial), **Salvar estado**, **Carregar estado**, **Trocar core**, **Controle**, **Sair do jogo**.
- **Save states:** ao focar em Salvar ou Carregar, abre à direita do menu uma fileira de 4 slots com miniatura (capturada da Surface com `PixelCopy`, do lado do shell), horário e "vazio". Salvar num slot ocupado pede confirmação no próprio slot ("Substituir?", A de novo).
- **Trocar core:** lista os cores que abrem a extensão do jogo, com o atual marcado. Trocar reinicia o jogo, e o aviso diz isso antes. Save state não migra entre cores.
- **Movimento:** abre em 200 ms (o quadro encolhe e o painel entra pela esquerda); fecha em 160 ms.

Dependências para a sessão de IPC/input (não editei nada disso):
- o contrato não tem `pause()`/`resume()`; o overlay precisa pausar o core;
- miniatura do save via `PixelCopy` na `SurfaceView` (dá pra fazer só no shell);
- trocar de core = desligar o atual e reconectar com outro `CoreInfo` usando a mesma URI.

### Controle na tela

Pensado para 20:9 em paisagem, com margem de 24 dp das bordas e fora da área do furo da câmera.

```
 [L2][L1]                    ═                    [R1][R2]

                                                     (Y)
   ┌─┐                                           (X)     (B)
 ┌─┘ └─┐   ( ◯ analógico flutuante )                (A)
 └─┐ ┌─┘
   └─┘              [select] [start]
```

- **Esquerda:** D-pad em cruz (132 dp) no canto inferior. O analógico é **flutuante**: nasce onde o polegar toca, na metade inferior esquerda fora do D-pad, com raio de 56 dp.
- **Direita:** losango de botões de 60 dp. A posição segue a máscara `BUTTON_*` (A embaixo, B à direita, X à esquerda, Y em cima). O rótulo pode mudar por core, sem usar símbolo de marca.
- **Ombros:** L1/L2 e R1/R2 como pílulas de 72 × 40 dp nos cantos superiores.
- **Centro:** Select e Start como pílulas pequenas embaixo; a alça do menu em cima.
- **Visual:** contorno de 1.5 dp em branco a 35%, preenchimento branco a 8%, rótulo em Manrope 700. Pressionado: preenchimento a 30%, escala 0.94 e um tique háptico curto.
- **Ajustes:** opacidade geral (padrão 70%), tamanho (80–130%) e modo de edição (arrastar pra mover, pinçar pra redimensionar), salvo por console.
- **Some sozinho** quando um controle físico é usado e volta no próximo toque na tela.

## Onde está no código

| Arquivo | O quê |
|---|---|
| `ui/theme/Theme.kt` | `AcColors`, `AcType`, `AcShapes`, `AcMotion` e `AnyConsoleTheme` |
| `ui/theme/Palette.kt` | paletas prontas, derivação dos tokens, contraste, hex e HSV (Kotlin puro, testado em `PaletteTest`) |
| `ui/theme/ThemeStore.kt` | paleta em uso e paletas do usuário |
| `ui/appearance/` | tela Tema, editor de paleta, barras de cor, miniaturas e prévia |
| `ui/components/` | trilho, tile, botões, capa gerada, ícones, modificador de foco |
| `ui/library/` | biblioteca, destaque, diálogos de detalhes e escolha de core |
| `ui/cores/` | tela de cores |
| `ui/empty/` | estados vazios e ilustração |
| `library/` | `GameLibrary` (jogos adicionados, em `SharedPreferences`) e catálogo de consoles |

## Screenshots (POCO F6 Pro, 05/12/2026)

Em `docs/design/screens/`. A biblioteca usa jogos de teste (arquivos falsos abertos pelo core `testpattern`, com o console trocado no seed só pra mostrar as fileiras).

| Arquivo | Tela |
|---|---|
| `00-no-cores.png` | estado vazio sem nenhum core |
| `01-no-games.png` | estado vazio com core, sem jogos |
| `02-library.png` | biblioteca, com o jogo mais recente no destaque |
| `03-cores.png` | tela de cores |
| `04-details.png` | diálogo de detalhes do jogo |
| `05-dpad-focus.png` | navegação por D-pad: foco na segunda fileira, alinhada no topo |
| `06-library-mgba.png` | biblioteca com a ROM de teste adicionada pelo seletor e o mGBA escolhido pela extensão |
| `07-mgba-running.png` | o mesmo jogo aberto no core mGBA a partir da biblioteca |
