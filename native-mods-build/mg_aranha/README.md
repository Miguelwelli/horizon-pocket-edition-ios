# MG Aranha 0.1.0 — Horizon 26.3

Mod nativo em Rust, feito do zero para o Miguel: vista a **Armadura Aranha**
vermelha e azul completa e ganhe os poderes — soltar teia e balançar com
física de pêndulo, puxar-se até o ponto da teia, escalar e andar nas paredes,
pular da parede e pousar sem dano de queda.

Mod de fã, sem ligação com a Marvel. A arte é original, desenhada por código.
Não é o `spider_man.hmod` de outra pessoa (aquele não tem armadura); este é
um mod novo, com a armadura como chave dos poderes.

## Instalar no iPhone (Starling iOS)

1. Abra o Starling, vá em **Options > Mods** e importe o arquivo
   `mg-aranha-0.1.0.hmod`.
2. Toque em **Build** e espere compilar.
3. Instale o novo IPA por cima do app (do mesmo jeito que você já fez com
   outros mods).
4. Abra o seu mundo. Se o mod não aparecer, feche e abra o jogo de novo
   (conteúdo de mod carrega na abertura do jogo).

## Pegar a armadura

Do jeito mais fácil, no **criativo**: abra o inventário e procure a aba
**MG Aranha** — as 4 peças estão lá (Máscara, Peitoral, Calça e Botas da
Aranha). Vista as 4.

Também dá por comando (com cheats ligados), uma peça de cada vez:

```
/give @s mg_aranha:aranha_helmet
/give @s mg_aranha:aranha_chestplate
/give @s mg_aranha:aranha_leggings
/give @s mg_aranha:aranha_boots
```

E no **sobrevivência**, por receita na bancada:

- **Máscara:** 4 lãs vermelhas + 1 linha no meio
  (`RRR` / `R linha R`)
- **Peitoral:** 5 lãs vermelhas + 3 lãs azuis embaixo
- **Calça:** 7 lãs azuis (formato de calça)
- **Botas:** 2 lãs azuis em cima + 2 lãs vermelhas embaixo

A proteção e a durabilidade são iguais às da armadura de ferro.

Com o conjunto completo vestido, aparece um **pontinho vermelho** embaixo da
mira: poderes ligados. Se tirar uma peça, os poderes desligam.

## Controles

### Teia e balanço (pêndulo)

- **Toque/controle:** pule e, no ar, **toque duas vezes no pulo** e
  **segure** o pulo para balançar. Solte o pulo para soltar a teia voando.
- **Teclado:** pule e **segure R** para balançar; solte o R para soltar.
- A teia gruda num bloco à frente e acima de você (prédio, árvore, montanha).
  Sem bloco alto por perto, ela não gruda — mire para um prédio.
- Durante o balanço: **para frente** bombeia (ganha velocidade), **correr
  (sprint)** bombeia mais e recolhe a corda aos poucos, **agachar** solta
  mais corda, **esquerda/direita** desvia o balanço para o lado.
- Barra branca embaixo da mira + risquinho branco saindo da mira = teia presa.

### Puxar-se até o ponto (zip)

- **Toque/controle:** no ar, **toque em agachar** mirando onde quer ir.
- **Teclado:** **segure Z** mirando o ponto.
- Você é puxado em linha reta até o bloco mirado (ou até um ponto no ar, se
  não tiver bloco na mira).

### Escalar e andar na parede

- Encoste numa parede e **segure para frente**: você gruda e sobe.
- **Para trás** desce, **esquerda/direita** anda de lado na parede,
  **agachar** segura parado grudado.
- **Pulo** pula para fora da parede. **Para trás + agachar** solta da parede.
- Ao passar do topo, um impulso ajuda a subir no telhado.
- Barra azul embaixo da mira = grudado na parede.

### Queda

Com a armadura completa, a distância de queda é zerada e a velocidade de
queda tem um teto: pousar depois do balanço não machuca (no seu mundo).

## Limites honestos desta v1

- **Use no seu mundo** (singleplayer/mundo seu). Num servidor de outra
  pessoa, o movimento é só previsão do seu aparelho: o servidor pode te
  puxar de volta ou expulsar por voo. É o mesmo limite de outros mods de
  movimento.
- A **linha da teia no mundo 3D ainda não é desenhada** — a API pública de
  mods não confirmou um desenho de linha no mundo. Por enquanto o HUD mostra
  o indicador (barra branca + risquinho). A física do balanço é de verdade.
- A câmera não vira de lado na parede (sem wall-run com câmera inclinada) e
  o corpo não muda de pose; você escala "em pé" grudado na parede.
- Esta v1 **não foi testada num iPhone de verdade** antes de entregar: ela
  foi montada e conferida estruturalmente (manifest, JSONs, texturas,
  receitas) e o código usa só APIs documentadas do Horizon 26.3, mas quem
  compila é o Starling no seu aparelho. Se o Build der erro, mande uma foto
  da tela do erro que a gente corrige na v2.

## Teste rápido (passou/falhou)

1. Criativo > aba **MG Aranha**: as 4 peças aparecem? Vista as 4 — a roupa
   vermelha/azul aparece no personagem e o pontinho vermelho surge embaixo
   da mira?
2. Perto de um prédio ou árvore alta: pule, toque duas vezes no pulo e
   segure — você balança preso na teia? Solte e voa mantendo a velocidade?
3. No ar, toque em agachar mirando um telhado — você é puxado até lá?
4. Encoste numa parede segurando para frente — sobe até o topo e consegue
   pular para fora da parede?
5. Caia de bem alto com a armadura — pousa sem perder coração?

Se algum passo falhar, mande foto do que aconteceu (e da tela de erro do
Build, se for o caso).

## Código

- `src/lib.rs` — poderes (teia/pêndulo, zip, escalada, HUD).
- `data/mg_aranha/` — itens (template da armadura de ferro), aba criativa,
  receitas.
- `assets/mg_aranha/` — modelos, texturas (desenhadas por código), nomes em
  português e inglês, visual vestido.
- Pin: Horizon 26.3, build `11cd4438f756aa5ed1fb90802dfde0cf7a9e38be`,
  mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0` (o mesmo do MG VR Box).
