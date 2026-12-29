# Changelog

As mudanças do Sinapse, da mais nova para a mais antiga. As versões seguem o [versionamento semântico](https://semver.org/lang/pt-BR/). Cada mudança entra primeiro em **Não lançado**. Ao criar a tag, essa seção vira a versão nova, com a data.

## [Não lançado]

## [0.2.0] - 2026-12-29

### Novo

- **Seção Worktrees:** branch, sessão em uso, linhas, arquivos, conflitos e commits sem push de cada pasta de trabalho dos projetos com sessão aberta.
- **Alertas do Git:** sessões na mesma pasta, conflito, operação não concluída, trabalho em risco e worktree sem pasta.
- **Aviso do GNOME** quando duas sessões trabalham na mesma pasta, com opção de desligar.
- **Cartão da sessão:** mostra de qual projeto é a worktree.
- **Espaços:** mostram só as sessões, as worktrees e os servidores MCP das pastas que você escolher.
- **Limites das IAs:** cota do Claude e do Codex no topo do painel, com horário do reinício e botão de atualizar.
- **Aviso do GNOME** quando um limite passa de 80% e de 95%.
- **GitHub por espaço, desligado por padrão:** PRs, issues, CI, revisões e alertas de segurança dos projetos abertos, com a conta do `gh` que você escolher.
- **Avisos do GNOME sobre PRs:** CI que falhou, aprovação, mudanças pedidas e conflito.

### Mudou

- **Uso da CPU por IA:** agora fica logo abaixo do hardware.
- **Seções que abrem e fecham:** fechadas, mostram o resumo e os alertas. Worktrees, uso da CPU e servidores MCP começam fechados.
- **Cartões de sessão compactos:** modelo, tokens, skills, limites e encerramento ficam em **Detalhes e controles**.
- **Opções de avisos:** agora ficam no botão **Avisos**, no topo.

## [0.1.0] - 2026-12-29

### Novo

- **Painel em tempo real:** CPU, GPU AMD, memória, disco e rede, com a parte da CPU que cada IA usa.
- **Sessões do Claude e do Codex:** tarefa, pasta, ação atual, modelo, contexto, tokens, subagentes e skills.
- **Servidores MCP do Claude:** estado e número de chamadas de cada um.
- **Avisos do GNOME:** sessão do Claude esperando por você, tarefa longa concluída e CPU ou GPU muito quente.
- **Modo econômico e limites:** a sessão cede a CPU a outros programas ou respeita um teto de CPU e de memória.
- **Encerrar sessão:** com confirmação e sem forçar.
- **Ocultar títulos e pastas:** para quando você compartilhar a tela.
- **Pacotes:** `.rpm` para Fedora e `.deb` para Ubuntu.

[Não lançado]: https://github.com/marcelofabianov/sinapse/compare/v0.2.0...develop
[0.2.0]: https://github.com/marcelofabianov/sinapse/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/marcelofabianov/sinapse/releases/tag/v0.1.0
