# Como instalar ou gerar o pacote

Há dois caminhos: baixar o pacote pronto, que é o mais simples, ou gerar o seu a partir do código.

- [Baixar e instalar](#baixar-e-instalar)
- [Pré-requisitos](#pré-requisitos)
- [Gerar no Fedora](#gerar-no-fedora)
- [Gerar no Ubuntu](#gerar-no-ubuntu)
- [Outras distros](#outras-distros)
- [Atualizar e remover](#atualizar-e-remover)
- [Problemas comuns](#problemas-comuns)

## Baixar e instalar

Baixe o arquivo da sua distro na [página da versão mais nova](https://github.com/marcelofabianov/sinapse/releases/latest). Depois, na pasta do download:

```bash
sudo dnf install ./Sinapse-*.rpm     # Fedora
sudo apt install ./Sinapse_*.deb     # Ubuntu
```

Para conferir se o download está íntegro, baixe também o `SHA256SUMS` e rode:

```bash
sha256sum --check --ignore-missing SHA256SUMS
```

## Pré-requisitos

### Para usar

| O que | Para quê |
|---|---|
| Linux de 64 bits (x86_64) com systemd | Modo econômico e limites |
| GNOME ou outro ambiente gráfico | Abrir a janela e receber os avisos |
| WebKitGTK 4.1, GTK 3 e `notify-send` | Instalados junto com o pacote |
| Placa AMD com o driver `amdgpu` (opcional) | Dados da GPU. Com outra placa, essa parte não aparece |
| Claude Code ou Codex (opcional) | Cartões de sessão |

### Para gerar o pacote

| Ferramenta | Versão |
|---|---|
| Git | Qualquer uma recente |
| Rust | 1.97 ou mais nova |
| Node.js | 22.12 ou mais novo |
| pnpm | 10 |
| Bibliotecas de desenvolvimento | As da sua distro, listadas abaixo |

O Rust da distro pode ser antigo demais. Instale pelo [rustup](https://rustup.rs). Para o Node.js, use o [site oficial](https://nodejs.org) ou um gerenciador como o `nvm`. Depois, instale o pnpm:

```bash
npm install -g pnpm@10
```

Confira antes de continuar:

```bash
rustc --version && node --version && pnpm --version
```

## Gerar no Fedora

**1. Instale as bibliotecas:**

```bash
sudo dnf install git gcc webkit2gtk4.1-devel openssl-devel
```

**2. Baixe o código e gere o `.rpm`:**

```bash
git clone https://github.com/marcelofabianov/sinapse.git
cd sinapse
pnpm install
pnpm tauri build --bundles rpm
```

**3. Instale:**

```bash
sudo dnf install ./src-tauri/target/release/bundle/rpm/Sinapse-*.rpm
```

## Gerar no Ubuntu

**1. Instale as bibliotecas:**

```bash
sudo apt update
sudo apt install git build-essential pkg-config libwebkit2gtk-4.1-dev libssl-dev librsvg2-dev
```

**2. Baixe o código e gere o `.deb`:**

```bash
git clone https://github.com/marcelofabianov/sinapse.git
cd sinapse
pnpm install
pnpm tauri build --bundles deb
```

**3. Instale:**

```bash
sudo apt install ./src-tauri/target/release/bundle/deb/Sinapse_*.deb
```

Gere o pacote na mesma versão do Ubuntu em que vai usá-lo, ou numa mais antiga. Um pacote gerado num sistema mais novo pode não abrir num mais antigo.

## Outras distros

Com as bibliotecas de desenvolvimento do WebKitGTK 4.1 e do OpenSSL instaladas, gere só o programa:

```bash
pnpm install
pnpm tauri build --no-bundle
./src-tauri/target/release/sinapse
```

Assim ele não aparece no menu, e o `notify-send` precisa ser instalado à parte.

## Abrir

Procure por **Sinapse** no menu de aplicativos ou rode `sinapse` no terminal.

## Atualizar e remover

Para atualizar com o pacote pronto, baixe o novo e instale-o do mesmo jeito.

Se você gera o seu, dentro da pasta do projeto, rode `git pull` e `pnpm install`, gere o pacote de novo e instale-o. Se a versão não tiver mudado, use `sudo dnf reinstall` ou `sudo apt install --reinstall` com o mesmo arquivo. Apague antes os pacotes antigos da pasta `bundle`.

Para remover:

```bash
sudo dnf remove sinapse   # Fedora
sudo apt remove sinapse   # Ubuntu
```

## O que foi testado

| Sistema | Compila e passa nos testes | Instala e abre | Uso real |
|---|---|---|---|
| Fedora 42 com GNOME | Sim | Abre; a instalação do pacote foi só simulada | Sim |
| Fedora 43 | Sim | Sim, em container | Ainda não testado |
| Ubuntu 24.04 | Sim | Sim, em container | Ainda não testado |
| Ubuntu 22.04 | Sim | Sim, em container | Ainda não testado |

Nos containers, o Sinapse abriu numa tela virtual. Lá não dá para conferir os avisos, o modo econômico, os limites nem os dados da GPU.

## Problemas comuns

**O modo econômico ou o limite de CPU não fica ligado.** O systemd do seu usuário precisa poder controlar CPU e memória:

```bash
cat /sys/fs/cgroup/user.slice/user-$(id -u).slice/user@$(id -u).service/cgroup.controllers
```

A resposta precisa ter `cpu` e `memory`. Sem `cpu`, o sistema não permite esses dois controles.

**Os avisos não aparecem.** Rode `notify-send teste`. Se nada aparecer, confira as notificações do ambiente gráfico e o modo "Não perturbe".

**A GPU não aparece.** O Sinapse só lê placas AMD com o driver `amdgpu`.

**Um erro do `pkg-config` fala em `webkit2gtk-4.1`.** Falta a biblioteca de desenvolvimento do passo 1. Versões do Ubuntu anteriores à 22.04 não a têm.
