# Larp Launcher

O executável é instalado ao lado de `BUILD.txt` e `series-s.cmd`. Na tela inicial, escolha Xbox Series S ou X e clique em **Jogar**. As preferências de perfil, introdução e consulta automática ficam em `%LOCALAPPDATA%\LarpLauncher\preferences.ini`.

Durante a partida, **Jogar** passa a **Fechar jogo**. Se o jogo continuar aberto após o pedido de saída, você pode aguardar ou confirmar **Forçar fechamento**. O launcher identifica o executável e o título da instalação antes de encerrar a sessão.

**Atualizações** consulta o canal da GPU ao abrir o launcher e a cada hora enquanto ele estiver aberto e ocioso. A instalação começa ao clicar em **Instalar atualização**. As informações de tamanho, pré-release, data e impacto declarado no cache vêm da release oficial. Uma instalação interrompida pode ser recuperada pelo botão da mesma aba.

O histórico em **Atualizações** registra a primeira versão observada neste PC e as mudanças seguintes. **Versões do projeto** exibe as notas do canal da GPU e mantém a última consulta disponível para leitura offline. **Sistema e logs** permite acompanhar as últimas linhas do log do jogo ou do cache.

**Cache de shaders** prepara o catálogo registrado em sessões anteriores e exibe os resultados da última execução. Os registros ficam em `launcher\offline-cache.log` e `launcher\offline-cache.err.log`. Os compiladores offline incluídos correspondem às builds AMD v1.2.3-amd.2, v1.2.4-amd e v1.3.0-amd e às builds NVIDIA v1.2.4 e v1.3.0 para Windows. O launcher seleciona o compilador pelo SHA-256 do runtime oficial. Para NVIDIA, use o catálogo registrado pelo seu Larp NVIDIA.

Para recompilar só a interface no Windows, execute `build-launcher.ps1`. O argumento `-Output` seleciona o destino. A imagem é incorporada ao executável. O pacote de distribuição traz os scripts, os fontes e os patches dos dois runtimes.

## Instalar o port ou trocar de versão

Para uma instalação nova, extraia a pasta Larp do ZIP em um local separado da pasta do jogo. Abra o launcher e acesse **Atualizações → Verificar atualização**. O botão **Instalar pacote FULL** instala a versão compatível com a GPU. Depois, indique a pasta que contém o executável do jogo em **Configurações → Caminhos**.

Em **Atualizações → Versões do projeto**, escolha uma versão e clique em **Instalar versão selecionada**. Em uma instalação existente, o launcher usa o pacote UPDATE correspondente. As opções do jogo e os saves ficam na instalação. O compilador offline incluído é compatível com as versões AMD e NVIDIA indicadas neste documento.

## Configurações e diagnóstico

Em **Configurações**, a primeira aba é **Ajustes rápidos** para editar gráficos e o limite de FPS. **Guardar preset** salva uma cópia pessoal em `%LOCALAPPDATA%\LarpLauncher\preset-rapido.ini`. **Usar preset** carrega um rascunho. **Salvar alterações** aplica o rascunho ao port.

Na aba de cache, **Verificar instalação** confere a pasta do jogo, o DirectX e a compatibilidade do compilador com o executável oficial. A tela **Atividade** registra as últimas 200 mensagens enquanto o launcher está aberto. Em **Sistema e logs**, **Relatório ZIP** grava localmente um resumo e, quando há amostras no log, um CSV de FPS.

Os seletores de perfil, threads, ajustes, preset e origem dos logs se abrem dentro do painel. Use Enter para escolher e Esc para recolher. A prévia mostra as últimas 250 linhas inteiras. A quebra de linha acompanha a largura da janela. Para ler uma parte anterior durante o acompanhamento, role para cima. Volte ao fim para acompanhar novos registros.

As opções da v1.2.4-amd e da v1.2.3-amd.2 em `RuntimeOptions.tsv` vêm de `SETTINGS` em `crates/larp-game/src/settings.rs` dos respectivos códigos-base. A tabela contém a versão, a seção, a chave e os valores aceitos, incluindo as chaves renomeadas listadas em `RENAMED_KEYS` da v1.2.4-amd. Para outros builds, o editor lê os comentários `Values:` do INI instalado. O limite de inicialização, o orçamento de streaming e a versão do FSR seguem as regras do script `bin/launch.ps1`.

## Arte do painel

[coast.jpg](coast.jpg) foi gerada com a ferramenta integrada ImageGen.

<details><summary>Prompt da ilustração</summary>

Ultrawide landscape 3:1 cinematic key art for a PC game launcher. Original painted South Florida at dusk, overlooking a causeway toward Miami-like waterfront art deco high rises. Right two thirds: strong graphic silhouette of tall wind-swept palms in foreground, tropical sky with layered peach coral sunset bands and lavender clouds above lit seafoam and flamingo pink waterfront towers; below, a long dark vintage sports coupe with red tail lights following a curve along the shore, small in scene. Wide atmospheric environment; lush illustrated art direction with confident screenprint shading and film grain, sophisticated and evocative like collectible travel cover art. Left third is deliberately quiet deep plum with open shadow and faint ocean horizon for a future white title overlay. Compose for a shallow panoramic crop emphasizing horizon and palm fronds around upper middle. Full bleed edge-to-edge. No lettering, text, typography, watermarks, numbers, logos, border or UI.

</details>
