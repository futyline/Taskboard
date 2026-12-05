# Taskboard

Kanban pessoal e portátil para Windows, em português brasileiro. Abra, organize suas tarefas e continue de onde parou — os dados ficam no seu computador.

**[Baixar a versão mais recente](https://github.com/futyline/Taskboard/releases/latest)** · [Releases](https://github.com/futyline/Taskboard/releases) · [Código-fonte](https://github.com/futyline/Taskboard)

![Taskboard no tema escuro, com tarefas fictícias de demonstração](docs/assets/taskboard-escuro.png)

## Baixar e executar

1. Abra a [página de releases](https://github.com/futyline/Taskboard/releases/latest) e baixe **Taskboard-portatil.zip** para Windows x64.
2. Extraia o ZIP numa pasta em que você tenha permissão para gravar.
3. Abra **Taskboard.exe**. Não há instalador, conta ou configuração de servidor.

O release também oferece o executável separado. O pacote portátil usa CRT estático, dispensando o redistribuível separado do Visual C++. A versão 0.1.0 foi executada em Windows x64; não foi validada numa instalação limpa nem em todas as versões do Windows.

Para atualizar, feche o aplicativo e substitua seus arquivos, preservando a pasta `data`.

Depois do primeiro uso, mantenha a pasta **data** junto ao executável. Para mover o aplicativo com suas tarefas, copie a pasta inteira. Os arquivos de checksums do release permitem conferir os downloads com `Get-FileHash -Algorithm SHA256`.

## Recursos

- Três colunas iniciais: **A fazer**, **Em andamento** e **Concluído**; nomes editáveis e até 12 colunas.
- Cartões compactos: somente texto fora da edição; etiquetas e formatação aparecem ao editar.
- Arraste pela superfície inteira do cartão, com prévia flutuante, sombra e destaque de destino.
- Botão **+ Nova coluna** ao lado do quadro e cores pastel para o fundo da coluna ou as bordas dos cartões.
- Salvamento automático a cada alteração, com cópia de recuperação e indicador de gravação.
- Exclusão com **Desfazer**; histórico do quadro durante a sessão, limitado a 80 operações.
- Temas **Sistema**, **Claro** e **Escuro**; fonte, tamanho, negrito, itálico e quebra de linha.
- Preferências separadas e roláveis. Tamanho e posição da janela persistidos, independentes da fonte.
- **Janela normal**, **Sempre à frente** e modo de área de trabalho experimental.
- Atalho global **Ctrl + Alt + T**, criação de atalho `.lnk` e inicialização opcional com Windows.

Rust + Slint, com renderização por software. O aplicativo não usa navegador ou WebView, não exige conta e não contém telemetria ou chamadas de rede no seu código.

## Uso rápido

Clique em **+ Nova tarefa** e digite. Enter insere uma linha. Fora da edição, o cartão mostra apenas o texto. Clique nele para editar e use **Pronto** ou clique no espaço livre para compactá-lo novamente. Etiqueta, negrito, itálico e excluir só aparecem durante a edição.

Segure em qualquer parte do cartão compacto e arraste. Uma prévia flutuante acompanha o cursor; solte sobre outro cartão para inserir antes dele ou em uma região livre da coluna para colocar no final. Não é necessário acertar um puxador pequeno.

O botão **+** ao lado das colunas cria uma nova coluna. Clique no círculo de cor do cabeçalho para escolher uma paleta pastel em Ajustes e aplicar ao **Fundo** ou às **Bordas dos cards**. Essas escolhas são salvas localmente e entram no histórico de desfazer.

**×** exclui e **Desfazer** recupera alterações do quadro. Ao excluir uma coluna, suas tarefas vão para a primeira coluna restante. O histórico de desfazer não continua após fechar o programa.

Em **Ajustes → Criar atalho na área de trabalho**, o aplicativo cria ou atualiza `Taskboard.lnk`. Usa a localização informada pelo Windows, incluindo redirecionamentos como OneDrive, e guarda o executável atual, seu diretório de trabalho e a pasta de dados. Há mensagem de sucesso ou erro. O atalho só é criado quando você pede; depois de mover o programa, execute a ação novamente.

**Iniciar com o Windows** começa desativado. Se ativado, registra o executável e a pasta de dados na chave de inicialização do usuário em `HKCU`. Desative antes de mover o programa e reative no novo local.

**Ctrl + Alt + T** chama a janela para frente enquanto o aplicativo estiver aberto; Ajustes informa se o atalho está ocupado. Minimizar mantém o processo aberto. Fechar encerra o aplicativo. Não há bandeja do sistema nesta versão.

## Modo de área de trabalho: experimental

**Janela normal é o padrão.** O modo **Na área de trabalho** usa `SetParent` para anexar a janela ao host do Explorer (`GetShellWindow` / `SHELLDLL_DefView`). Não é apenas uma janela mantida no fundo.

Os testes nativos confirmaram anexação, destaque, retorno ao host e preservação da posição. A intenção de **Trazer para frente** é destacar temporariamente a janela e retorná-la ao perder a ativação; também existe **Voltar à área de trabalho**.

**A interação visual completa e o ciclo automático de perda de foco ainda precisam de validação mais ampla.** Mostrar área de trabalho, reinício do Explorer, versões diferentes do shell e monitores com DPI diferentes podem exigir ajustes. Quando o host não está disponível ou o Windows recusa a integração, o aplicativo informa a falha e preserva o modo anterior; na inicialização, pode retornar à janela normal.

## Dados locais e recuperação

Os dados ficam em `data/taskboard.json`, ao lado do executável. Você também pode escolher outra pasta:

```powershell
.\Taskboard.exe --data-dir ".\meu-quadro"
```

O programa grava um arquivo temporário, sincroniza a escrita, preserva a versão anterior em `taskboard.bak` e substitui o principal com `MoveFileExW(REPLACE_EXISTING | WRITE_THROUGH)`. **Salvo neste dispositivo** só aparece depois de a gravação terminar.

Se o principal estiver corrompido e houver backup válido, o original é preservado como `taskboard.corrompido-<data>.json`. Sem dados recuperáveis, o aplicativo informa o problema e preserva os arquivos. Uma versão futura do formato não é sobrescrita. Em falha de gravação, os dados continuam na memória e o fechamento normal é impedido; corrigir o problema e editar ou fechar novamente repete a tentativa.

O arquivo não é criptografado. O backup é apenas uma versão anterior: faça cópias periódicas da pasta `data`. Nenhum mecanismo de gravação elimina todos os riscos de falha física do dispositivo.

## Desempenho observado

Amostra do pacote publicado em release, Windows x64, quadro vazio em segundo plano, após três segundos de estabilização:

| Medida | Observação |
|---|---:|
| Executável | 10,89 MiB |
| Memória residente | 22,40 MiB |
| Memória privada | 5,50 MiB |
| CPU em dez segundos | Nenhum tempo adicional detectado nesta amostra (0 s contabilizados) |

São amostras desta máquina, não garantias de consumo universal nem comparação controlada com o Bloco de Notas. Em repouso, o código não implementa consulta periódica por timer ou animações permanentes. A rolagem automática usa timers somente durante o arraste; a edição de texto e o toolkit têm seus próprios eventos internos.

## Compilar

Requer Rust estável para `x86_64-pc-windows-msvc`, ferramentas C++ do Visual Studio e Windows SDK.

```powershell
.\scripts\build.ps1
```

O resultado fica em `dist/Taskboard.exe`. O script aplica CRT estático e remapeia os caminhos locais de compilação, inclusive nas dependências. `Cargo.lock` fixa as versões utilizadas. Um `cargo build --release` simples usa as opções padrão do Rust/MSVC e pode depender de `VCRUNTIME140.dll`.

## Testes e validação

```powershell
cargo test --release --locked
```

**8 testes passaram** na preparação da versão: persistência Unicode e preferências, movimentação/reordenação/exclusão, recuperação de corrupção e ausência do arquivo principal, rejeição de dados inválidos/futuros, falha de escrita, compatibilidade dos dados antigos e persistência das cores, e criação/leitura idempotente de um `.lnk` real com espaços e Unicode.

O teste de integração do executável percorreu os controles de arraste com eventos internos de ponteiro, comparou memória e disco e verificou reabertura em outro processo sem alteração no JSON. As renderizações clara e escura e o painel rolável foram inspecionados. Ainda não foi concluído um teste manual completo de todos os comportamentos de janela. Inicialização com Windows e redirecionamento real de OneDrive não foram exercitados alterando a configuração do usuário.

Ferramentas de diagnóstico opcionais, sempre com uma **pasta vazia exclusiva de teste**:

```powershell
.\Taskboard.exe --smoke-test --data-dir ".\teste-smoke"
.\Taskboard.exe --shortcut-test --data-dir ".\teste-atalho"
.\Taskboard.exe --desktop-diagnostic --data-dir ".\teste-desktop"
.\Taskboard.exe --check-data --data-dir ".\teste-smoke"
python scripts/inspect-imports.py dist/Taskboard.exe
```

Os testes produzem arquivos locais e tarefas fictícias. Eles não criam atalhos na área de trabalho; o teste de `.lnk` usa o destino isolado. Não use uma pasta de dados pessoais para esses comandos. A screenshot acima usa somente tarefas fictícias de demonstração.

## Licença e atribuição

O código próprio do Taskboard é distribuído sob a [licença MIT](LICENSE). As dependências mantêm suas licenças; veja [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). O Slint é utilizado nesta distribuição desktop sob a Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0.

[![Made with Slint](docs/assets/made-with-slint.png)](https://slint.dev)
