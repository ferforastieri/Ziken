# Ziken TVCG — Impacto

A direção do Estudo 06 combina o símbolo Rastro A e as letras Crista D. Os lockups vetoriais em `assets/brand/ziken-impacto-dark.svg` e `ziken-impacto-light.svg` têm variações para fundos escuros e claros. Ziken é o nome curto na interface. TVCG significa Trading Videogame Card Gaming.

A composição alterna cabeçalho grafite, coral `#ff5626` nas ações, amarelo na faixa de navegação e papel quente `#faf6ee` nas páginas. O ferrugem `#a63212` funciona como cor de texto em superfícies claras. Barlow Condensed 800 dá peso aos títulos. Archivo é a fonte de leitura e controles, inclusive no chat. A arte do Blaziken protagoniza o Início e o Torchic identifica o assistente. Reutilize mídia local já atribuída ou imagens do catálogo carregadas sob demanda.

## Navegação e composição

- Início abre com o Ziken Grade, seguido de galeria e atalhos. O topo reúne Início, Grading, Galeria, Loja, Painel e Treinador, com acesso à busca, conversa e menu. Conta, moderação quando permitida e links legais ficam no menu.
- A galeria usa cartas cadastradas e preços de referência originais, com ficha de catálogo, seleção por toque ou teclado e gesto horizontal. Os controles anterior e próximo oferecem a mesma ação sem gesto.
- O Painel reúne laudos, preços e o último time disponível na conta. O Treinador apresenta os integrantes desse time selecionáveis e dá acesso a Times, Batalha e Pokédex.
- A conversa mantém fundo claro, histórico à esquerda no desktop e acesso a Recentes no celular. O painel lateral e a página completa usam o mesmo compositor. Expandir conserva rascunho, mensagens e carta em foco. A consulta de preço aponta para a ficha e para a loja filtrada; reservas dependem do estoque e de confirmação.
- Páginas de serviço usam cabeçalhos e superfícies compartilhados. Estados vazios, carregamento e erro usam textos específicos. Use área de toque de 44 px, foco visível, áreas seguras e controles que também funcionem por teclado.

## Estilos

O CSS compilado é distribuído pelo Dioxus. Edite `assets/app.source.css` e gere `assets/app.css` com a CLI do Tailwind 4.1.18:

```sh
tailwindcss -i assets/app.source.css -o assets/app.css --minify
```

As fontes locais são registradas em `src/main.rs`. A mesma árvore Dioxus atende a web e o Android nativo. Preserve o redimensionamento com teclado e evite animações contínuas no Android.
