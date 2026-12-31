# Larp Launcher Project 1.8.6

A versão estável 1.8.6 usa a interface Rust. Para uma instalação nova, extraia o ZIP e execute **Larp/LarpLauncher.exe**. Após preparar os shaders, a tela de campanha permite jogar o prólogo ou começar do save Island Dreams. Uma campanha existente continua disponível em Saves. Para compilar o launcher no Windows com Rust MSVC e o Windows SDK, execute `cargo build --release --locked` na pasta `rust`.


Launcher Windows para o port LarpCity, com instalação FULL, troca de versão e preparação offline de pipelines AMD e NVIDIA.

O pacote estável atende placas AMD Radeon e NVIDIA GeForce.

A janela tem tamanho fixo de até 1240 × 760 pixels, limitado pela área útil da tela. Na prévia dos logs, as cores destacam erros e avisos. O histórico apresenta as notas com títulos e listas.

## Biblioteca e navegação

A Biblioteca mostra a ação correspondente à instalação ou à sessão em andamento. Abra os ajustes rápidos ao lado do perfil Series S/X ou acompanhe a preparação do cache no botão principal. Use **Ctrl+K** para localizar telas e recursos e **Alt+←** para voltar. A última sessão observada até o encerramento fica registrada nesta instalação.

## Mods e saves

Use **Mods → Explorar mods** para abrir a página oficial de um mod do Port Watch e instalar os pacotes com suporte direto. Em **Meus mods**, ative ou desative os pacotes reconhecidos. Em **Saves**, consulte o título e a porcentagem dos slots atuais e dos backups.

## Servidores online

Na Biblioteca, **Servidores online** mostra a lista pública do [AmericasM](https://americasm.tech), um multiplayer instalado à parte. **Entrar no servidor** abre o AmericasM, que inicia o jogo com o runtime e os ajustes dele. A lista só é consultada com essa tela aberta.

## Instalação

Baixe o ZIP em [Releases](https://github.com/Bielpixel/larp-launcher-project/releases). Extraia a pasta **Larp** em um local separado da pasta do jogo. Abra **LarpLauncher.exe** e clique em **Instalar o port**. O launcher escolhe o FULL compatível com a GPU e pede a pasta do jogo quando necessário. Use **Preparar cache** para antecipar a compilação quando houver um preparador compatível. Quando ele estiver indisponível, você pode iniciar pelo botão **Jogar**.

Se o port já estiver instalado, copie o conteúdo da pasta **Larp** do ZIP para a raiz da instalação. Use **Atualizações → Versões do projeto** para selecionar outra versão.

## Atualizar o launcher

Em **Atualizações → Verificar atualização**, a área do launcher mostra a versão instalada e consulta a release estável de Bielpixel/larp-launcher-project. A verificação automática usa a preferência de consulta ao abrir e se repete a cada hora. Clique em **Atualizar launcher** para baixar o pacote do seu canal, verificar sua integridade e reiniciar o aplicativo.

## Compiladores automáticos

O GitHub procura novos pacotes Windows a cada seis horas. Para cada runtime compatível, compila a adaptação offline no commit do port, testa a CLI e publica o executável. Uma mudança incompatível no port exige revisão do patch. Em **Cache de shaders**, o botão **Instalar preparador** aparece quando falta o binário compatível. O launcher verifica o SHA-256 do download e mostra o nome do arquivo instalado. Use **Preparar cache** para iniciar a compilação. O primeiro download requer internet. A cópia verificada fica disponível para uso offline. [Acompanhar os builds](https://github.com/Bielpixel/larp-launcher-project/actions/workflows/compilers.yml)

## Compilação e compatibilidade

Para compilar a interface legada, use PowerShell e .NET Framework:

```powershell
.\source\build-launcher.ps1 -Output "$pwd\LarpLauncher.exe"
```

O preparador offline reconhece pelos hashes oficiais as builds Windows AMD v1.2.3-amd.2, v1.2.4-amd e v1.3.0-amd, além das builds Windows NVIDIA v1.2.4 e v1.3.0. Para recompilar um preparador, extraia o ZIP upstream correspondente, aplique o patch offline na raiz do Rust e execute `cargo build --release -p larp --locked` com as ferramentas listadas em [source/README-launcher.md](source/README-launcher.md).

O histórico acompanha as versões desde o primeiro executável. [Histórico de mudanças](CHANGELOG.md)

Os patches do runtime acompanham a licença GPL-3.0-or-later do Larp. Os pacotes disponibilizados contêm o launcher e seus auxiliares. Os arquivos do jogo, saves, logs e caches da instalação são locais. [LarpCity upstream](https://github.com/larpcity/larp)
