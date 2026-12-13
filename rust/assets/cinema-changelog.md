# Histórico do Larp Launcher Project

A numeração abaixo identifica as etapas do **launcher**. As versões 1.0 a 1.4 foram reconstruídas a partir do protótipo, dos ZIPs preservados e de seus fontes. Um mesmo pacote antigo já reunia mudanças de várias etapas. A versão principal disponível para download é a **1.8.6**. Números como `v1.2.4-amd` identificam o **port LarpCity** instalado pelo launcher.

**A versão 1.5 é mais indicada para quem usa placa de vídeo AMD Radeon.** A instalação do port e a preparação offline do cache foram testadas em AMD. O suporte NVIDIA está **em testes, com validação pendente**, tanto no pacote principal quanto na variante de prioridade normal.

## 1.8.6 — Mods, Port Watch e saves

- **Mods** tem catálogo por categoria, busca, prévias e filtro de instalação direta. Os pacotes reconhecidos aparecem em **Meus mods**, com controles de ativação e desativação.
- **Ver no Port Watch** abre a página oficial dentro do launcher com WebView2. A **Ficha rápida** mostra descrição, galeria, versões e relatos de compatibilidade.
- **Saves** separa os slots que aparecem em **Carregar jogo** dos backups. Cada slot mostra o título e o progresso gravado pelo jogo. Restaurar um backup guarda primeiro os saves atuais.
- Corrigidas a validação do pacote FULL 1.3.1 AMD e a detecção de caminhos do jogo em instalações novas.

A instalação e os controles dos mods foram testados em pastas isoladas. A compatibilidade dentro do jogo varia conforme o mod e o port. Em alguns casos, a gravação do cache de shaders pode atingir o tempo limite.

Para atualizar, use **Atualizações → Verificar launcher**. Para instalar em outra pasta, extraia o ZIP AMD-NVIDIA e abra **Larp/LarpLauncher.exe**.

## 1.8.6-beta.4 — Tela de saves mais clara

- **No jogo agora** mostra os saves disponíveis em **Carregar jogo**, com título, porcentagem e indicação de slot manual ou automático.
- **Backups** mostra as cópias agrupadas por data. Cada cópia tem seu botão **Restaurar este backup** e preserva os saves atuais antes de aplicar a restauração.
- **Continuar jogo** e **Começar do fim do prólogo** ficam no topo da tela.

Para testar, selecione o canal **Beta** em **Atualizações**. Para uma instalação separada, extraia o ZIP e abra **Larp/LarpLauncher.exe**.

## 1.8.6-beta.3 — Título e progresso dos saves

- **Saves** mostra o título da missão e a porcentagem de conclusão gravada pelo jogo em cada slot, incluindo o salvamento automático.
- Cada backup mostra o título e o progresso do save mais recente. Selecione o backup para ver os slots que ele contém.
- Quando um arquivo tem um cabeçalho sem percentual legível, a tela mostra **Progresso indisponível**.

A leitura do perfil de campanha foi verificada com o save do prólogo e com arquivos locais do LarpCity 1.3.1. A versão estável disponível pelo atualizador é a 1.8.5.

Para testar, selecione o canal **Beta** em **Atualizações** e aplique a atualização. Para uma instalação separada, extraia o ZIP e abra **Larp/LarpLauncher.exe**.

## 1.8.6-beta.2 — Mods e Port Watch integrado

- **Explorar mods** abre a página oficial do mod dentro do launcher. Use **Voltar ao catálogo** para retomar a seleção ou **Ficha rápida** para ver descrição, galeria, versões e compatibilidade no visual do launcher.
- **Meus mods** mostra os pacotes reconhecidos, inclusive os desativados. Os controles de ativação valem na próxima sessão do jogo. Instale pela ficha em **Explorar mods**.
- O catálogo tem 12 novos pacotes com instalação direta. Launchers e carregadores saíram da lista. Mods que exigem VISE precisam do VISE 0.4.0 instalado e ativo.
- A página integrada usa o Microsoft Edge WebView2. A ficha rápida continua disponível em caso de falha na integração.

As instalações dos pacotes foram testadas em pastas isoladas. A validação dos mods dentro do jogo continua pendente.

Quem selecionou o canal **Beta** pode baixar a atualização pelo launcher. Para testar em uma pasta nova, extraia o ZIP e abra **Larp/LarpLauncher.exe**.

## 1.8.6-beta.1 — Catálogo e instalação de mods

Esta é uma versão de teste para Windows. A versão estável continua na 1.8.5. Para voltar, abra **Atualizações**, selecione **Estável** e use **Voltar à estável**. A troca de canal não remove mods instalados.

- Em **Mods → Explorar mods**, filtre por port e categoria, consulte as imagens e veja a proporção de relatos positivos no Port Watch. As avaliações da comunidade não garantem compatibilidade com a sua versão do port.
- Marque **Só instalação direta** para baixar Menyoo DX12 4.1.0, VISE 0.4.0 ou Simple Camera 0.5.0. Instale o VISE antes do Simple Camera. O launcher verifica o SHA-256 dos pacotes e bloqueia conflitos conhecidos.
- Em **Meus mods**, ative ou desative o Menyoo sem apagar as configurações. Os demais mods do catálogo têm instalação manual.
- Corrigidas a validação do pacote FULL 1.3.1 AMD e a gravação do caminho do jogo para o PowerShell.

**Limites do teste** — Os três pacotes foram instalados em pasta temporária. O funcionamento dentro do jogo e a combinação dos mods ainda precisam de validação. Mods executam código de terceiros. Use apenas projetos em que confia. A preparação de shaders pode atingir o tempo limite ao gravar o cache.

**Como testar** — Extraia o ZIP em uma pasta separada e abra **Larp/LarpLauncher.exe**. O ZIP não inclui o jogo nem os mods.

## 1.8.5-beta.1 — Catálogo e instalação de mods

Esta é uma versão de teste para Windows. A versão estável continua na 1.8.4.

- Em **Mods → Explorar mods**, filtre por port e categoria, consulte as imagens e veja a proporção de relatos positivos no Port Watch. As avaliações da comunidade não garantem compatibilidade com a sua versão do port.
- Marque **Só instalação direta** para baixar Menyoo DX12 4.1.0, VISE 0.4.0 ou Simple Camera 0.5.0. Instale o VISE antes do Simple Camera. O launcher verifica o SHA-256 dos pacotes e bloqueia conflitos conhecidos.
- Em **Meus mods**, ative ou desative o Menyoo sem apagar as configurações. Os demais mods do catálogo têm instalação manual.
- Corrigidas a validação do pacote FULL 1.3.1 AMD e a gravação do caminho do jogo para o PowerShell.

**Limites do teste** — Os três pacotes foram instalados em pasta temporária. O funcionamento dentro do jogo e a combinação dos mods ainda precisam de validação. Mods executam código de terceiros. Use apenas projetos em que confia. A preparação de shaders pode atingir o tempo limite ao gravar o cache.

**Como testar** — Extraia o ZIP em uma pasta separada e abra **Larp/LarpLauncher.exe**. O ZIP não inclui o jogo nem os mods.

## 1.8.4 — Otimizar para meu PC

Em **Configurações → Ajustes rápidos**, clique em **Otimizar para meu PC** para comparar seus ajustes com as recomendações do próprio Larp. Confira as diferenças e as dicas do port antes de clicar em **Aplicar recomendações**.

- O perfil Series S ou X fica sincronizado com o menu do port ao aplicar a mudança sugerida.
- O launcher protege edições pendentes e pede uma nova análise se os arquivos mudarem durante a revisão.
- A análise requer um port com o comando `recommend` e um arquivo de configurações criado pelo jogo. Testada no LarpCity 1.3.1 com Radeon RX 6700 XT.

## 1.8.3 — Interface Cinema em Rust

- A Biblioteca recupera o degradê da capa, a faixa de atalhos e o tempo de jogo no rodapé.
- As abas, listas e opções mantêm cantos arredondados durante a seleção. Voltar recupera a subaba anterior.
- Atualizações reúne a consulta do port, os detalhes do pacote e os controles do launcher.
- Cache de shaders mostra o progresso, a estimativa de tempo e a verificação do preparador lado a lado. Os controles de preparação e de threads ficam na barra inferior.
- A prévia dos logs usa Consolas e permite escolher a origem dos registros.
- Corrigida a verificação do compilador quando o Windows PowerShell herda caminhos de módulos incompatíveis.

## 1.8.2 — Launcher em Rust

- Interface Rust com Biblioteca, configurações, cache de shaders, sistema e logs, histórico de versões e backups da campanha.
- A primeira instalação oferece “Pular prólogo?” depois de preparar os shaders, quando ainda não existe campanha nem escolha salva.
- Busca com Ctrl+K, navegação com Alt+Seta para a esquerda, presets, diagnóstico da sessão e exportação em CSV e ZIP.
- Compatibilidade com o atualizador do Cinema 1.8.1 e com a prévia Rust. O pacote Windows mantém os compiladores para AMD e NVIDIA.

## 1.8.1 — Pular prólogo e progresso da campanha

- Na primeira escolha de campanha, responda a “Pular prólogo?” para começar do início ou continuar após a introdução.
- Com um save ativo, a tela Saves exibe o último ponto salvo e o horário registrado pelo jogo.
- Usar Island Dreams e restaurar um backup agora levam um clique. O launcher guarda a campanha atual antes da troca.

## 1.8.0 — Campanhas e primeira instalação

- Nova tela de saves com backup e restauração de campanha.
- A primeira instalação encaminha o jogador à preparação dos shaders e à escolha da campanha.

- O cartão do launcher apresenta as notas por versão em **O que mudou**.

Créditos: o save Island Dreams foi enviado por Ev0o.

## 1.7.9 — Salvamento de configurações

- O botão indica alterações pendentes e confirma a gravação. É possível editar e salvar novamente na mesma sessão.
- Removido o preset específico da RTX 5060. Os demais presets e os ajustes manuais continuam disponíveis.

## 1.7.8 — AMD e NVIDIA

- Pacote estável para AMD e NVIDIA, com atualização pelo launcher nos dois canais anteriores.
- Acesso ao GitHub na tela de atualizações e orientação quando logs, histórico ou lista de versões estão vazios.
- Progresso da preparação offline em porcentagem e pipelines processados. Instalação do preparador junto ao diagnóstico.

## 1.7.7 — Larp Launcher Project

- Novo nome do repositório e das releases. Instalador, catálogo e consulta de preparadores passam a usar o novo endereço.

## 1.7.6 — Progresso do cache na Biblioteca

- O cartão Cache de shaders acompanha a fila inicial do jogo e a preparação offline, com contagem de pipelines pendentes e percentual quando o total é conhecido.

## 1.7.5 — Navegação em Atualizações

- Verificar atualização é a primeira aba e abre ao clicar em Atualizações.

## 1.7.4 — Barra de preparação

- A barra do cache de shaders tem trilho escuro, pontas arredondadas e preenchimento em degradê de pêssego a rosa.

## 1.7.3 — Preparadores para versões candidatas

- O gerador e o launcher reconhecem versões RC do port Windows AMD e NVIDIA. O preparador é selecionado pela assinatura exata do runtime instalado.
- Novos preparadores incluem um arquivo SHA-256 para permitir a verificação durante o limite de consultas da API.

## 1.7.2 — Instalação durante o limite da API do GitHub

- O launcher usa os metadados do catálogo quando o GitHub sinaliza limite de consultas. O download continua vindo da release oficial e passa pela validação de tamanho e SHA-256.

## 1.7.1 — Instalação das versões de teste

- O instalador aceita os dois exemplos de configuração e o guia de geração de quadros incluídos nos pacotes oficiais.
- A tela Atualizações identifica falhas durante a instalação e exibe o motivo.

## 1.7.0 — Interface e catálogo de versões

- Janela fixa de até 1240 × 760, com navegação compacta, maior contraste e acabamento comum entre Biblioteca, configurações, cache, sistema, atualizações e busca.
- A prévia dos logs destaca os níveis das mensagens e preserva a quebra de linha e o acompanhamento ao vivo. Notas de versão ganham títulos, listas e trechos de código formatados.
- A consulta de versões recupera o histórico pelo índice de releases quando a listagem do GitHub vem vazia ou com um único resultado. A seleção manual inclui candidatas compatíveis com a GPU. A atualização automática prioriza versões estáveis.

## 1.6.1 — Identidade visual da Biblioteca

A capa apresenta o numeral VI em degradê, o estado do jogo em destaque e uma faixa única para cache, placa de vídeo e runtime.

## 1.6.0 — Biblioteca e navegação

- A Biblioteca mantém a arte panorâmica com contraste reforçado e apresenta o estado do jogo ao lado da ação correspondente. Os controles de perfil aparecem quando são aplicáveis.
- Acesso direto a ajustes rápidos, acompanhamento do cache e logs de sessão. O cartão do runtime aponta para atualização ou recuperação quando disponível.
- Busca de telas e recursos por mouse ou Ctrl+K, com suporte a acentos, setas e Enter. O botão Voltar e Alt+← recuperam a tela anterior.
- Registro local da data e duração da última sessão que o launcher acompanhou até o encerramento. Sessões automáticas de captura de pipelines ficam de fora.

## 1.5.5 — Atualização do próprio launcher

O launcher compara sua versão com a release estável do seu repositório, sinaliza atualizações e instala o ZIP do canal principal ou NVIDIA de teste. Verifica o SHA-256 do pacote e sua versão antes de fechar o aplicativo, preserva os arquivos do port e mantém backup durante a troca.

## 1.5.4 — Instalação explícita do preparador

A tela de cache identifica a dependência ausente e oferece **Instalar preparador** quando existe um download compatível. A instalação verifica o SHA-256, preserva os logs da preparação e exibe o nome do executável instalado. **Preparar cache** inicia a compilação em uma ação separada.

## 1.5.3 — Compiladores automáticos e detecção da GPU

- A cada seis horas o GitHub Actions consulta os pacotes UPDATE para Windows compatíveis com o catálogo do launcher, a partir da versão 1.3.0. Ele verifica o ZIP e o runtime, usa o commit de BUILD.txt, aplica o patch da GPU, compila e testa a interface de linha de comando. Se o patch exigir adaptação, o build falha antes da publicação.
- Ao preparar o cache, o launcher usa o compilador incluído ou busca o gerado para o SHA-256 exato do runtime. Verifica o download e reutiliza a cópia local. Os compiladores automáticos têm validação em GPU pendente.
- O jogo pode iniciar enquanto o compilador estiver indisponível. Instalações FULL acompanham o catálogo do canal. O jogador pode trocar de versão antes da primeira preparação.
- A Biblioteca e o atualizador verificam o identificador PCI do adaptador de vídeo. Na instalação com Parsec e Radeon, a Biblioteca exibe RX 6700 XT e o driver da AMD.

## 1.5.2 — Preparação offline para o port 1.3.0

- A instalação FULL passa a selecionar v1.3.0-amd em Radeon e v1.3.0 em NVIDIA. O launcher reconhece o SHA-256 de cada runtime e inicia o preparador correspondente. Os preparadores anteriores continuam disponíveis.
- O botão de parar, a detecção de preparações em andamento e o bloqueio de atualização durante a compilação reconhecem os novos executáveis.
- Em teste isolado na RX 6700 XT, 32 pipelines reais foram compilados. Uma segunda preparação reaproveitou os 32. A seleção do preparador NVIDIA foi verificada com o runtime oficial. A execução e o desempenho em uma GeForce continuam em testes.
- O código-base AMD corresponde ao commit `5abf5e339654a07935ed4b27d3a696c1d3f61f0c` do port. O código-base NVIDIA corresponde a `f2d29fea48a920b608c2e750d25ebfe06e0288c2`. A variante NVIDIA experimental usa prioridade normal nos workers offline.

## 1.5.1 — Detecção de atualizações do port

- O atualizador reconhece o pacote AMD em releases compartilhadas com NVIDIA e Linux. A instalação v1.2.4-amd detecta o UPDATE v1.3.0-amd. O download usa a tag oficial da release e a validação confere a versão da GPU no pacote.

## 1.0 — Iniciar o jogo no Windows

- O primeiro executável passou a abrir o port a partir de uma instalação existente, pelo fluxo do `series-s.cmd`.
- A Biblioteca ganhou seleção entre Xbox Series S e Series X. Para o Series X, o launcher informa o perfil ao runtime na inicialização, evitando que uma preferência anterior do jogo substitua a escolha.
- O launcher passou a guardar as preferências de perfil, introdução e consulta de atualizações entre sessões.

## 1.1 — Preparação offline e distribuição para AMD

- O preparador offline passou a usar os catálogos de shaders e pipelines registrados em sessões do jogo. Ele grava o resultado no cache local e salva o progresso para retomada.
- Foram preservados preparadores para os runtimes AMD `v1.2.3-amd.2` e `v1.2.4-amd`. O launcher confere o SHA-256 do executável do port para escolher o preparador correspondente.
- A distribuição em ZIP reuniu o executável Windows, scripts, fontes e patches dos preparadores para instalação junto ao port. O primeiro ZIP preservado, `Larp-Launcher.zip`, já contém também componentes da interface Cinema.

## 1.2 — Interface Cinema, configurações e diagnóstico

- A Biblioteca ganhou arte panorâmica, barra de título escura integrada, cantos arredondados, animações e cartões com GPU, runtime instalado e resumo do cache.
- Durante a sessão, **Jogar** muda para **Fechar jogo**. Se a saída normal demorar, o jogador pode aguardar ou confirmar o fechamento forçado. O launcher identifica a sessão da instalação antes de encerrá-la.
- Biblioteca, Configurações, Sistema e logs e Atualizações passaram a compartilhar a navegação. Os seletores se expandem no próprio painel, com suporte a Enter e Esc. As barras de rolagem acompanham o tema escuro.
- A prévia ao vivo exibe as últimas 250 linhas do log selecionado. Linhas longas se ajustam à largura da janela. Rolar para cima permite ler um trecho anterior e voltar ao fim retoma o acompanhamento.
- O editor ganhou ajustes rápidos, pesquisa, presets gráficos e um preset pessoal. É possível editar gráficos, inicialização, controles e caminhos, revisar o rascunho e salvar alterações.
- As listas de opções passaram a consultar as definições do runtime AMD conhecido ou os comentários do INI instalado. O editor preserva valores existentes. Foram corrigidos os campos de AMD Anti-Lag 2, retenção de pipelines em RAM, idioma e FPS do menu F10. O limite de inicialização segue o arquivo `options.ini`.
- O diagnóstico reúne hardware, verificação da instalação e do DirectX, atividade recente e relatório ZIP com amostras de FPS quando disponíveis no log.
- A aba Atualizações passou a consultar as releases oficiais pelo canal da GPU, avisar quando há atualização, exibir notas e registrar as versões observadas naquele PC. A última consulta fica disponível para leitura offline.

## 1.3 — Instalação FULL, troca de versão e catálogos de referência

- Em uma pasta nova, o launcher passou a oferecer o pacote FULL. Em uma instalação existente, a aba **Versões do projeto** permite selecionar a versão e instalar o UPDATE correspondente. O instalador verifica a integridade dos arquivos e permite recuperar uma atualização interrompida.
- A preparação ganhou a ação **Parar preparação** e registros separados para progresso e erros.
- Foram preservadas duas distribuições deste estágio. O arquivo `Larp-Launcher-Cinema.zip` contém o launcher e os auxiliares. O pacote local `Larp-Launcher-Cinema-com-referencia.zip` também inclui os catálogos binários de shaders e pipelines e as listas de pipelines desenhados e de quads. Esse catálogo de referência veio de uma instalação AMD.

## 1.4 — Preparador NVIDIA experimental

- O pacote `Larp-Launcher-Cinema-NVIDIA.zip` acrescentou um compilador offline para o port Windows NVIDIA `v1.2.4`, com seleção por hash do runtime. A preparação usa o catálogo registrado na instalação NVIDIA.
- **NVIDIA em testes · validação pendente.** A compatibilidade do binário com esse runtime foi identificada. O reaproveitamento do cache no jogo e o tempo de abertura em hardware NVIDIA seguem em avaliação.

## 1.5 — Pacote unificado e preparação guiada

- O ZIP principal reúne os dois preparadores AMD e o preparador experimental NVIDIA. Em uma instalação vazia, a Biblioteca mostra **Instalar o port** e escolhe um FULL compatível com a GPU e com os preparadores incluídos.
- Quando falta a pasta do jogo, a Biblioteca oferece **Configurar jogo**. A detecção reutiliza caminhos válidos e procura nas proximidades. O botão destacado **Detectar pasta do GTA** também busca nas unidades locais, priorizando as pastas GTA6.Xbox.v1.0.2.1-CYBERLEEK e GTA6.Xbox.v1.0.2.1. Havendo várias cópias, exibe os caminhos encontrados.
- Após uma nova instalação FULL, **Preparar cache** é a ação principal até a primeira preparação terminar. O launcher registra a conclusão e libera **Jogar**.
- Se faltar o catálogo, o launcher abre uma sessão curta do jogo, espera pelo menos dez segundos após a janela aparecer e verifica se houve gravação de pipelines. Quando há registros suficientes, fecha a sessão e continua a preparação. Se o menu não gerar registros, orienta o jogador a entrar na partida.
- O painel estima o tempo restante a partir do ritmo da fila e informa a duração ao concluir. **Parar preparação** também reconhece um compilador que permaneceu ativo após reabrir o launcher.
- O preset opcional **RTX 5060 · 1080p / 16 GB** foi incluído para Ryzen 7 5700X, com Series S recomendado, DLSS Qualidade, geração de quadros 2×, Reflex, limite de 40 FPS e orçamento de streaming de 2.500 MB. O usuário escolhe quando aplicar o perfil.
- **NVIDIA em testes · validação pendente.** Um teste na RTX 5060 encontrou 58.278 arquivos de cache, cerca de 980 MB. Em outra abertura, o log apontou para um diretório diferente e listou zero entradas. Ainda falta confirmar o reaproveitamento em uma nova abertura com o diretório correto e medir o tempo até entrar no jogo.

### 1.5 experimental — NVIDIA com prioridade normal

O segundo ZIP da release altera a prioridade dos workers do preparador NVIDIA para normal. A seleção e a inicialização do modo offline foram verificadas. **O ganho de desempenho na RTX 5060 está pendente de teste comparativo** com o mesmo catálogo e a mesma quantidade de threads.

## Testes registrados até a 1.5

| Área | Resultado registrado |
| --- | --- |
| Interface | Nove telas verificadas nos tamanhos mínimo, normal e maximizado. |
| Sessão, logs e configurações | Testados o fechamento do jogo, as linhas longas na prévia e a persistência das opções depois de salvar e reabrir. |
| Instalação AMD | Testados o FULL oficial v1.2.4-amd e a troca por UPDATE para v1.2.3-amd.2 em instalação isolada. |
| Preparação AMD | Preparador executado com catálogo real. Fluxo de liberação do botão Jogar também verificado com preparação simulada. |
| NVIDIA | Criação de arquivos observada. Reutilização pelo jogo, tempo de abertura e efeito da prioridade normal pendentes. |
