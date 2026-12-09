# Changelog

O histórico está organizado por etapas de desenvolvimento. Os títulos descrevem as mudanças e não atribuem números retroativos ao launcher.

## Instalação do zero e primeira preparação

- A Biblioteca mostra **Instalar o port** em uma pasta nova. O launcher detecta AMD ou NVIDIA e baixa o FULL oficial compatível com o compilador offline incluído.
- A aba **Atualizações** consulta a GPU e o canal instalado, mostra versões e notas oficiais, instala a versão selecionada e mantém o histórico local. A instalação verifica o SHA-256 do ZIP e do runtime. Uma atualização interrompida pode ser recuperada.
- A Biblioteca encaminha para **Configurar jogo** quando falta o caminho. A busca automática reaproveita caminhos válidos e procura nas pastas próximas. O botão coral **Detectar pasta do GTA** busca nas unidades locais, prioriza as pastas identificadas por versão e mostra os caminhos quando encontra mais de uma cópia.
- Depois de uma instalação FULL nova, **Preparar cache** antecede **Jogar**. A conclusão da primeira preparação é registrada na instalação.
- Se faltar um catálogo, o launcher abre uma sessão curta. Espera pelo menos 10 segundos após a janela aparecer e pela gravação do catálogo. Depois encerra a sessão e retoma a preparação. Se o jogo ficar no menu, o launcher orienta a entrar na partida.
- A tela de cache passou a mostrar o tempo restante conforme o ritmo da fila e o tempo total na conclusão. **Parar preparação** funciona também quando o launcher reabre com o compilador ainda rodando.

## Suporte NVIDIA e perfis

- Foi criado um compilador offline para o Larp oficial **v1.2.4 Windows NVIDIA**. O pacote unificado inclui também os compiladores AMD **v1.2.3-amd.2** e **v1.2.4-amd**. O launcher escolhe pelo SHA-256 do runtime.
- Foi criada uma variante experimental que roda os workers offline NVIDIA em prioridade normal. A seleção do binário e a inicialização do modo offline foram validadas. O ganho de velocidade em uma RTX 5060 ainda precisa ser medido.
- O preset **RTX 5060 · 1080p / 16 GB** adicionou ajustes para o Ryzen 7 5700X com DLSS Qualidade, geração de quadros 2×, Reflex, limite de 40 FPS, texturas um nível abaixo e orçamento de streaming de 2.500 MB. O modo indicado para esse perfil é Series S.

## Interface Cinema e ajustes

- A interface ganhou arte panorâmica, barra de título escura integrada, cantos arredondados e transições. Biblioteca, Configurações, Sistema e logs, Cache de shaders e Atualizações passaram a compartilhar a mesma navegação.
- A Biblioteca mostra GPU, build instalada e resumo do cache. O botão de jogar acompanha a sessão e permite fechamento normal, espera ou fechamento forçado mediante confirmação.
- Os seletores passam a expandir dentro do painel. A rolagem segue a paleta escura. A prévia dos logs quebra linhas de acordo com a largura da janela, oferece acompanhamento ao vivo e preserva o texto para leitura e cópia.
- Foram adicionados ajustes rápidos, presets gráficos, preset pessoal, pesquisa e edição de gráficos, inicialização, controles e caminhos. A lista de opções passou a usar os valores do runtime quando disponíveis e a preservar valores antigos.
- Foram corrigidos os valores de AMD Anti-Lag 2, retenção de pipelines em RAM, idioma e FPS do menu F10. O limite de inicialização continua seguindo `options.ini`.
- Sistema e logs reúne hardware, verificação de arquivos, atividade, amostras de FPS e exportação de diagnóstico.

## Primeira versão do launcher

- Executável Windows para abrir o port por seus scripts e escolher **Xbox Series S** ou **Xbox Series X**.
- Preparação offline de shaders e pipelines para builds AMD compatíveis. O compilador usa o catálogo registrado em sessões anteriores e grava pontos de retomada.
- Distribuição em ZIP para instalar junto ao port, com executável, scripts, compiladores offline e fontes.

## Validação disponível

- As nove telas foram verificadas em tamanho mínimo, normal e maximizado. Também foram testados o fechamento de sessão, a quebra de linhas longas, a persistência de configurações e a restauração do fluxo após preparação simulada.
- Foram testados um FULL oficial AMD v1.2.4 e a troca para v1.2.3-amd.2 por UPDATE em uma pasta isolada. O preparador AMD foi executado com um catálogo real.
- Os logs do teste NVIDIA confirmaram criação de arquivos de cache. Também mostraram uma abertura usando uma pasta diferente da que continha os arquivos. O tempo final de abertura e a melhora da variante experimental continuam em avaliação.
