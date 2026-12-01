# YT DL Portable

Downloader com interface nativa em Rust para Windows 10/11 x64. Cole o link de um vídeo ou playlist, escolha os formatos e a pasta de destino e clique em **Baixar arquivos**.

- **Baixar vídeo (MP4 / H.264 + AAC):** seleciona a melhor fonte acessível, sem exigir H.264/AAC do site. O yt-dlp verifica a disponibilidade dos formatos antes de selecioná-los (`--check-formats`), evitando escolher faixas anunciadas pelo site que recusam o download. O FFprobe verifica os codecs do arquivo salvo, inclusive quando ele já existe. Vídeo AV1, VP9, HEVC ou outro codec é convertido para H.264 de 8 bits (`yuv420p`); áudio incompatível é convertido para AAC. Faixas já compatíveis são preservadas sem recodificação. O resultado é MP4 para reprodução em players comuns; a conversão pode levar mais tempo.
- **Baixar somente áudio (MP3):** áudio convertido em MP3 com qualidade VBR máxima.
- **As duas opções:** salva o vídeo com som e um MP3 separado, em duas etapas. A etapa de áudio faz uma nova requisição ao site. Vídeos avulsos ficam em `Videos` e MP3s em `Audio` dentro do destino escolhido (por padrão, `Downloads`), evitando conflitos entre arquivos intermediários.
- O nome é o título original do vídeo. Caracteres proibidos no Windows são adaptados e títulos longos são limitados a 180 bytes. Downloads existentes são reaproveitados; MP4s incompatíveis são substituídos somente depois da conversão e da verificação dos codecs. Vídeos distintos com títulos iguais podem colidir.
- **Playlists:** baixa todos os itens disponíveis e cria uma pasta com o nome da playlist dentro do destino escolhido, com subpastas `Videos` e `Audio`. Os arquivos recebem a posição na lista antes do título, por exemplo `Minha playlist/Audio/001 - Música.mp3`. Isso também se aplica a links de vídeos que incluem uma playlist. O nome da pasta é adaptado às regras do Windows e limitado a 100 bytes; se o título não estiver disponível, usa o identificador da lista. Todos os MP4s concluídos passam pela verificação de codecs, inclusive quando outro item falha. Uma falha é informada ao final; arquivos já concluídos são mantidos.
- **Pasta de downloads:** clique em **Escolher pasta** para selecionar o destino no seletor nativo do Windows. A escolha fica salva em `data/download-directory.txt` e é recuperada na próxima abertura. **Abrir pasta** abre o destino selecionado. Sem uma preferência salva, o destino é `Downloads` ao lado do aplicativo.
- Interface escura com campos e botões maiores, ícone de CD com download na janela e no executável, e rolagem para janelas menores.

## Usar o portable

Extraia `YT_DLPortable-windows-x64.zip` em uma pasta gravável e abra `YT_DLPortable.exe`. Mantenha a pasta `bin` junto do executável. Não é necessário instalar Rust, Python, yt-dlp, FFmpeg ou Deno no computador de destino.

```text
YT_DLPortable.exe
bin/
  yt-dlp.exe
  ffmpeg.exe
  ffprobe.exe
  deno.exe
licenses/
Downloads/       (criada ao usar)
data/           (temporários e cache do Deno)
```

Os downloads ficam no destino escolhido; por padrão, em `Downloads` ao lado do aplicativo. Dados de trabalho e a preferência de destino ficam em `data` ao lado do aplicativo, independentemente da pasta de onde ele é aberto. A configuração externa do yt-dlp é ignorada e seu cache é desativado. O runtime recebe caminhos locais explícitos. O Windows pode manter seus próprios registros de execução.

A interface permanece responsiva durante o download. Abra **Detalhes do download** para consultar erros do site ou da conversão. Aguarde terminar para fechar a janela; esta versão não possui cancelamento. Conteúdos que exigem login, cookies ou proteção adicional podem falhar; não há configuração de autenticação na interface.

Se ocorrer HTTP 403, o site recusou uma requisição de download. A seleção de formatos acessíveis também se aplica ao áudio MP3, mas não garante resolver bloqueios que atinjam todos os formatos ou a conexão. O erro original do yt-dlp aparece no status (passe o mouse para ler a mensagem completa) e nos detalhes.

Para corrigir um MP4 AV1 baixado pela versão anterior, feche o player e baixe o mesmo link novamente com a opção de vídeo marcada. O aplicativo verifica o arquivo reaproveitado e converte os codecs incompatíveis, preservando o nome. Se a conversão falhar, mantém o original.

## Compilar e empacotar

Requer Rust 1.90 ou superior com toolchain MSVC, ferramentas C++ do Visual Studio, PowerShell e acesso à internet. Na raiz do projeto:

```powershell
./scripts/package.ps1
```

O script baixa as dependências portáteis, verifica o SHA-256 publicado do yt-dlp, compila em release e gera `dist/YT_DLPortable/` e `dist/YT_DLPortable-windows-x64.zip`. O ZIP não inclui downloads nem dados de uso existentes. `Cargo.lock` fixa as dependências Rust. As dependências externas são obtidas de suas releases atuais e reaproveitadas de `.portable-cache`; seus hashes ficam no pacote.

Para baixar novamente as dependências e gerar um pacote atualizado, feche o aplicativo e execute:

```powershell
./scripts/package.ps1 -RefreshDependencies
```

Para desenvolvimento, `cargo build` compila a interface. Copie a pasta `bin` do pacote para junto do executável em `target/debug` antes de executá-lo.

Os ícones ficam em `assets` e são incorporados na compilação. Para regenerá-los, execute `./scripts/generate-icons.ps1`. O `build.rs` localiza o compilador de recursos do Windows SDK (`rc.exe`); também é possível informar seu caminho pela variável de ambiente `RC`.

## Verificação manual

Não executar testes automatizados neste projeto. Valide manualmente: vídeo apenas, áudio apenas, ambos, playlist nos três modos, link inválido, nenhuma opção marcada, dependência ausente e execução em uma pasta com espaços e acentos. Confirme a pasta com o nome da playlist, a numeração dos itens, a seleção de um destino com espaços e acentos e a recuperação da preferência ao reabrir. Cancele também o seletor de pastas e confirme que o destino anterior é mantido. Confirme vídeo H.264 (`yuv420p`) e áudio AAC no MP4, reprodução no player padrão, MP3 separado e nomes dos arquivos. Confira também um vídeo cuja origem não seja MP4, um MP4 AV1 já existente e uma origem sem H.264 para validar a conversão. Experimente falha de rede, um item indisponível na playlist e consulte os detalhes exibidos.

## Dependências e fontes

- [yt-dlp oficial](https://github.com/yt-dlp/yt-dlp): executável Windows autossuficiente, com scripts EJS incluídos.
- [Guia JavaScript/EJS](https://github.com/yt-dlp/yt-dlp/wiki/EJS): Deno é o runtime recomendado.
- [Deno](https://github.com/denoland/deno): runtime JavaScript portátil.
- [FFmpeg builds de Gyan](https://www.gyan.dev/ffmpeg/builds/): build essentials estática, incluindo FFmpeg e FFprobe.

Licenças das ferramentas são incluídas em `licenses`. Consulte as licenças e obrigações de distribuição dos respectivos projetos antes de redistribuir seus binários; a build FFmpeg de Gyan é GPL.
