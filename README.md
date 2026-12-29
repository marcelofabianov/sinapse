<p align="center"><img src="src-tauri/icon.svg" width="96" alt=""></p>

# Sinapse

Painel em tempo real que mostra o que as IAs fazem com o hardware do seu computador. Ele também avisa quando uma sessão precisa de você e permite limitar ou encerrar sessões do Claude e do Codex.

<p align="center"><img src="_docs/imagens/painel.png" width="900" alt="Painel com o uso da CPU por IA, os cartões de hardware, as sessões abertas, as worktrees e os espaços no topo"></p>

<p align="center"><em>Os projetos e títulos da imagem são fictícios.</em></p>

## O que mostra

- **Limites das IAs:** quanto da cota do Claude (5 horas e semana) e do Codex você já usou, e quando ela reinicia. A barra fica amarelo a partir de 80% e vermelho a partir de 95%.
- **Núcleo:** quanto da CPU cada IA usa agora. O brilho muda quando a CPU ou a GPU esquenta.
- **Hardware:** CPU por núcleo, GPU, memória da GPU, RAM, disco e rede, com os últimos 60 segundos.
- **Linha do tempo:** CPU total e a parte de cada IA nos últimos 3 minutos.
- **Sessões do Claude e do Codex:** tarefa, pasta, branch, ação atual, modelo, esforço, contexto, tokens, subagentes, skills, CPU e memória.
- **Worktrees:** as pastas de trabalho dos projetos com sessão aberta. Mostra a branch, quem está usando, linhas adicionadas e removidas, arquivos novos, modificados e em conflito, commits sem push e a distância até a `develop` ou a `main`.
- **Servidores MCP do Claude:** quais estão conectados, quais falharam e quantas chamadas cada um recebeu.
- **Gemini, OpenCode e Ollama:** CPU, memória, sessões e processos, quando estão abertos.

Cada parte do painel é uma seção que abre e fecha com um clique. Fechada, ela vira uma linha com o resumo e os alertas. O Sinapse lembra o que você deixou aberto.

O hardware é lido 4 vezes por segundo, e os processos e as sessões, 1 vez por segundo. O Git é lido a cada 5 segundos.

A seção Worktrees destaca o que pede atenção:

- duas ou mais sessões trabalhando ao mesmo tempo na mesma pasta
- conflito, ou merge, rebase, cherry-pick ou revert não concluído
- trabalho sem commit ou sem push, sem sessão aberta há mais de 1 hora
- worktree cuja pasta não existe mais

## Espaços

Um espaço mostra só as sessões, as worktrees e os servidores MCP das pastas que você escolher. Serve para separar, por exemplo, o trabalho dos projetos pessoais. Clique em **Criar espaços**, escolha uma pasta e dê um nome.

- O espaço inclui tudo o que está dentro das pastas dele. Uma worktree em outro lugar acompanha o projeto dela.
- O hardware e a linha do tempo continuam mostrando a máquina inteira.
- O painel conta as sessões que ficaram de fora e marca com ▲ o espaço em que uma sessão espera por você.
- Os avisos do GNOME valem para todos os espaços.
- Gemini, OpenCode e Ollama só aparecem em **Todos**, porque o Sinapse não sabe em que pasta eles estão.

## Limites do Claude e do Codex

A seção **Limites das IAs** usa o que as ferramentas já deixam no seu computador. O botão **Atualizar** funciona de um jeito em cada uma:

- **Codex:** consulta o próprio Codex, pela internet, sem abrir conversa nem gastar tokens. Sem clicar, o valor vem dos registros das sessões.
- **Claude:** relê o último valor recebido, que muda quando o Claude responde em alguma sessão. O Claude Code não documenta como outro programa pode pedir esse número na hora.

O Claude Code entrega os limites só à [barra de status](https://code.claude.com/docs/en/statusline), nos planos de assinatura. Se você usa o plugin `herdr-agent-usage`, não precisa fazer nada. Sem ele, salve os limites num arquivo:

1. Instale o `jq` e crie `~/.claude/sinapse-limites.sh`:

   ```bash
   #!/bin/bash
   pasta=~/.local/state/sinapse
   mkdir -p "$pasta"
   jq -c 'select(.rate_limits) | {rate_limits}' > "$pasta/.novo.$$"
   if [ -s "$pasta/.novo.$$" ]; then mv "$pasta/.novo.$$" "$pasta/claude-limits.json"; else rm "$pasta/.novo.$$"; fi
   ```

2. Em `~/.claude/settings.json`, adicione:

   ```json
   "statusLine": { "type": "command", "command": "bash ~/.claude/sinapse-limites.sh" }
   ```

Se você já tem uma barra de status, não troque o comando dela: faça o seu script passar os mesmos dados para este.

## GitHub (opcional)

O GitHub começa desligado. Para ligar, abra **Editar espaços**, clique em **Ligar ao GitHub…** e escolha uma das contas do seu [`gh`](https://cli.github.com). Cada espaço usa a conta dele, então os projetos do trabalho não são consultados com a conta pessoal.

- **Por projeto:** PRs e issues abertas, última versão, CI da branch principal e alertas de segurança.
- **Por worktree:** a PR da branch, com CI, revisão, conversas abertas e conflito com a base.
- **Para você:** quantas PRs esperam a sua revisão e quantas issues estão com você.
- **Avisos do GNOME:** CI de uma PR que falhou, PR aprovada ou com mudanças pedidas e PR com conflito.

O Sinapse consulta só os projetos com sessão aberta, a cada 2 minutos ou quando você clica em **Atualizar**. Ele não altera nada no GitHub.

## O que controla

| Ação | O que faz |
|---|---|
| **Avisos do GNOME** | Avisa quando uma sessão espera por você há 5 segundos, quando termina uma tarefa de mais de 30 segundos, quando duas sessões trabalham na mesma pasta, quando um limite passa de 80% e de 95% e quando a CPU ou a GPU fica acima de 90 °C por 10 segundos |
| **Modo econômico** | Faz a sessão e tudo o que ela abriu cederem a CPU quando outro programa precisa |
| **Limites** | Define um teto de CPU e de memória para a sessão. Acima do teto de memória, ela fica lenta, mas não é encerrada |
| **Encerrar** | Pede para a sessão sair, com confirmação e sem forçar |
| **Ocultar títulos e pastas** | Esconde os detalhes na tela e nos avisos, para quando você compartilhar a tela |

Bom saber:

- O limite de memória conta só o que for usado depois de ligado.
- O Sinapse não encontra nos registros do Codex quando ele espera uma resposta. Esse aviso só vale para o Claude.
- O Codex não restaura o terminal ao ser encerrado assim. Se a digitação ficar estranha, digite `reset`.
- Os avisos param quando o Sinapse fecha. Os limites continuam até você tirá-los ou a sessão terminar.

## Pré-requisitos

- **Para usar:** Linux de 64 bits com systemd e um ambiente gráfico, de preferência o GNOME. O que mais ele precisa é instalado junto com o pacote.
- **Opcional:** Git, para a seção Worktrees. Sem ele, ela não aparece.
- **Opcional:** [`gh`](https://cli.github.com) com pelo menos uma conta, para os dados do GitHub.
- **Opcional:** placa AMD com o driver `amdgpu`, para os dados da GPU. Com outra placa, essa parte não aparece.

O Sinapse tem pacote para **Fedora** (`.rpm`) e **Ubuntu 22.04 ou mais novo** (`.deb`). Foi desenvolvido no Fedora 42 com GNOME; no Ubuntu, foi testado só em containers.

## Instalação

Baixe o pacote da sua distro na [página da versão mais nova](https://github.com/marcelofabianov/sinapse/releases/latest) e, na pasta do download, instale-o:

```bash
sudo dnf install ./Sinapse-*.rpm     # Fedora
sudo apt install ./Sinapse_*.deb     # Ubuntu
```

Depois, abra o **Sinapse** pelo menu de aplicativos.

O **[guia de instalação](INSTALACAO.md)** mostra também como gerar o pacote a partir do código, atualizar e remover, o que foi testado e os problemas comuns.

## Como funciona

O Sinapse usa [Tauri 2](https://tauri.app): a coleta é em Rust, e a interface, em Svelte e TypeScript. Ele não usa root. Só acessa a internet se você ligar o GitHub ou clicar em **Atualizar** nos limites.

| Parte | De onde vem |
|---|---|
| CPU, memória e processos | `/proc`, com a biblioteca `sysinfo` |
| GPU, temperaturas, disco e rede | Arquivos do kernel em `/sys` |
| Sessões do Claude | `~/.claude/sessions` e `~/.claude/projects` |
| Servidores MCP do Claude | `~/.cache/claude-cli-nodejs` |
| Sessões do Codex | `~/.codex/sessions` e `~/.codex/session_index.jsonl` |
| Worktrees | Comando `git`, só com leitura |
| GitHub | Comando `gh`, só com leitura |
| Limites do Claude | Dados da barra de status do Claude Code |
| Limites do Codex | `~/.codex/sessions` e, ao atualizar, o comando `codex app-server` |
| Modo econômico e limites | systemd do seu usuário |

### Como a conta é feita

- Cada processo conta para a IA mais próxima acima dele. Um build iniciado pelo Claude entra no uso do Claude.
- 100% de CPU é a máquina inteira, não um núcleo.
- A memória é a soma dos processos. O que eles compartilham conta mais de uma vez, então o valor real é um pouco menor.
- Quando o modelo roda na nuvem, aparece só o que a ferramenta executa neste computador.
- O Codex não registra o uso de skills. O número vem dos arquivos `SKILL.md` que ele abriu.
- As linhas são a diferença para o último commit. Um arquivo novo conta como arquivo; suas linhas só contam depois do `git add`.
- Commits sem push e a distância até a base valem pelo último `git fetch`, que o Sinapse não faz por conta própria.
- A PR de uma worktree é a PR aberta com o nome da branch. PRs de forks ficam de fora.
- Os alertas de segurança só aparecem se a conta tiver permissão para vê-los.
- O stash é do projeto inteiro, não de uma worktree.
- O estado do MCP é o último que o Claude registrou, não um teste feito na hora.

### Limites por sessão

Terminais costumam deixar várias sessões no mesmo grupo de recursos. Por isso, a sessão limitada passa para um grupo próprio, `sinapse-<pid>-<início>.scope`, e fica nele até terminar, mesmo depois de tirar os limites. Para ver os grupos:

```bash
systemctl --user list-units 'sinapse-*'
```

## Privacidade

- Os registros do Claude e do Codex contêm as conversas inteiras. O Sinapse os lê sem alterar e aproveita só os campos do painel.
- Perguntas, respostas e comandos não são guardados nem exibidos. Os títulos das tarefas aparecem, e você pode ocultá-los.
- Do Git, o painel mostra nomes de projeto, pasta e branch, e contagens. Nomes de arquivos e mensagens de commit não aparecem.
- Com o GitHub ligado, o Sinapse envia a ele o nome do repositório e das branches em uso, com a conta que você escolheu. O token vem do `gh` a cada consulta e não é guardado nem exibido.
- As métricas não são gravadas nem enviadas. Ficam salvas só as suas preferências: avisos, seções abertas e espaços, com o nome, as pastas e a conta do GitHub de cada um.

Esses registros são formatos internos e podem mudar numa atualização do Claude ou do Codex. Se isso acontecer, algumas informações podem sumir dos cartões.

## Desenvolvimento

Prepare o ambiente pelos [pré-requisitos do guia](INSTALACAO.md#pré-requisitos). As mudanças de cada versão ficam no [CHANGELOG.md](CHANGELOG.md).

```bash
pnpm tauri dev       # abre com recarga automática
pnpm check           # confere os tipos da interface
pnpm test            # testa o filtro dos espaços
```

Dentro de `src-tauri`:

```bash
cargo test                                  # testes que não dependem do sistema
cargo test --test control -- --ignored      # limites e saída, com o systemd real
cargo clippy --all-targets -- -D warnings   # lint
cargo run --example coleta                  # imprime as métricas em JSON
cargo run --example sessoes                 # imprime as sessões abertas em JSON
cargo run --example projetos                # imprime as worktrees em JSON
cargo run --example limites                 # imprime os limites do Claude e do Codex
cargo run --example github -- <conta>       # consulta o GitHub e imprime em JSON
```

Os testes com o systemd usam processos criados por eles e não tocam nas suas sessões. As saídas de `sessoes`, `projetos` e `github` incluem títulos, pastas ou branches; confira antes de compartilhar.

| Pasta | O que tem |
|---|---|
| `src/` | Interface |
| `src-tauri/src/metrics/` | Hardware e uso por IA |
| `src-tauri/src/sessions/` | Sessões, subagentes, skills e MCP |
| `src-tauri/src/git/` | Worktrees e trabalho pendente |
| `src-tauri/src/github/` | PRs, issues e CI, pelo `gh` |
| `src-tauri/src/quotas/` | Limites do Claude e do Codex |
| `src-tauri/src/control/` | Limites e encerramento |
| `src-tauri/src/notices.rs` | Avisos do GNOME |

## Licença

[MIT](LICENSE)
