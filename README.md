<div align="center">

  <img src="assets/icons/integrated/icon.png" alt="Logo do nanoMIDIPlayer" width="112" />

  # nanoMIDIPlayer · Rust

  **Suas músicas favoritas. Menos peso no seu PC.**

  Um port nativo do nanoMIDIPlayer, reescrito em Rust para quem quer tocar MIDI sem deixar o computador de lado.

  [![Rust](https://img.shields.io/badge/Rust-Native-DEA584?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
  [![Windows](https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=for-the-badge&logo=windows&logoColor=white)](#-comece-a-tocar)
  [![DirectX](https://img.shields.io/badge/DirectX-11-65A30D?style=for-the-badge)](#-feito-para-diferentes-computadores)

  [![Build](https://github.com/bomdiaaoba4-web/nanoMIDIPlayer-rust/actions/workflows/build.yml/badge.svg)](https://github.com/bomdiaaoba4-web/nanoMIDIPlayer-rust/actions/workflows/build.yml)
  [![Licença](https://img.shields.io/github/license/bomdiaaoba4-web/nanoMIDIPlayer-rust?color=8B5CF6)](LICENSE)
  [![Stars](https://img.shields.io/github/stars/bomdiaaoba4-web/nanoMIDIPlayer-rust?color=EAB308)](https://github.com/bomdiaaoba4-web/nanoMIDIPlayer-rust/stargazers)

  [**Baixar código-fonte**](https://github.com/bomdiaaoba4-web/nanoMIDIPlayer-rust/archive/refs/heads/main.zip) · [**Como compilar**](#-comece-a-tocar) · [**Reportar um problema**](https://github.com/bomdiaaoba4-web/nanoMIDIPlayer-rust/issues)

</div>

---

## 🎹 Sobre o projeto

O nanoMIDIPlayer sempre teve uma ideia simples: permitir que você toque suas músicas MIDI usando instrumentos virtuais e o próprio teclado do computador.

Este port nasceu com uma proposta igualmente simples: manter a experiência familiar do aplicativo original, mas repensar o que acontece por trás da interface. O motor MIDI, a comunicação com o sistema e a renderização foram implementados em Rust, sem precisar de Python para executar.

A prioridade é deixar o aplicativo leve, inclusive em computadores mais antigos, sem abrir mão dos controles que fazem parte da experiência.

## ✨ O que você encontra aqui

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🎵 MIDI do seu jeito</h3>
      Reprodução de arquivos MIDI, ajuste de velocidade, pausa, entrada e saída MIDI e automação de teclado.
    </td>
    <td width="50%" valign="top">
      <h3>🎨 Uma interface familiar</h3>
      Temas personalizáveis, controles conhecidos, atalhos globais e integração com o Hub original.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <h3>⚡ Menos trabalho para o PC</h3>
      O motor MIDI funciona independentemente da interface, que só precisa ser redesenhada quando necessário.
    </td>
    <td valign="top">
      <h3>🛠️ Compatibilidade em primeiro lugar</h3>
      DirectX 11 como primeira opção, com um modo por software e renderizadores alternativos.
    </td>
  </tr>
</table>

## 🖥️ Feito para diferentes computadores

Você não precisa ter uma placa de vídeo de última geração para experimentar o projeto. No Windows, a versão R6 seleciona automaticamente o renderizador disponível.

| Computador | Caminho preferencial |
| :--- | :--- |
| Intel HD Graphics antiga | DirectX 11, feature level 10.0 ou superior |
| Intel UHD, Iris e Arc | DirectX 11 por hardware |
| NVIDIA GeForce e AMD Radeon | DirectX 11 por hardware |
| Sem aceleração gráfica funcional | DirectX 11 WARP, renderizado pela CPU |
| Outros ambientes compatíveis | DirectX 12, Vulkan ou OpenGL |

> [!NOTE]
> A compatibilidade depende do Windows, dos drivers e do hardware. O modo WARP é uma alternativa quando a GPU não funciona corretamente, não uma garantia de desempenho idêntico ao de uma placa de vídeo.

### Uma interface que respeita os recursos do PC

| Modo | Limite aproximado de atualização da interface |
| :--- | ---: |
| DirectX 11 em hardware moderno | 60 FPS |
| DirectX 11 em hardware antigo | 30 FPS |
| DirectX 11 WARP (CPU) | 20 FPS |
| Janela minimizada no DirectX 11 | Sem renderização gráfica |

Esses limites não restringem a reprodução MIDI. A interface e o motor de reprodução possuem ritmos de atualização independentes.

## 🚀 Comece a tocar

### 1. Prepare o ambiente

Para compilar no Windows 10 ou 11, instale:

- [Rust estável (MSVC)](https://rustup.rs/)
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/), com **Desktop development with C++** e Windows SDK.

### 2. Obtenha o código

Você pode [baixar o ZIP do projeto](https://github.com/bomdiaaoba4-web/nanoMIDIPlayer-rust/archive/refs/heads/main.zip) ou clonar pelo Git:

```sh
git clone https://github.com/bomdiaaoba4-web/nanoMIDIPlayer-rust.git
cd nanoMIDIPlayer-rust
```

### 3. Compile e execute

Abra a pasta do projeto e dê dois cliques em **compilar.bat**. O script verifica as dependências, executa os testes e gera o arquivo `nanoMIDIPlayer.exe`.

Depois, basta abrir **iniciar.bat** ou o próprio executável.

Também é possível compilar e iniciar diretamente pelo terminal:

```bat
compilar.bat --run
```

> [!TIP]
> Depois de compilar, o aplicativo não precisa de Python para funcionar. Se a janela não abrir, experimente o modo de compatibilidade abaixo.

<details>
<summary><b>⚙️ Opções de inicialização e diagnóstico</b></summary>

<br>

| Arquivo | O que faz |
| :--- | :--- |
| `iniciar.bat` | Escolhe o renderizador automaticamente |
| `iniciar_directx11.bat` | Força DirectX 11 por hardware |
| `iniciar_directx.bat` | Atalho equivalente para DirectX 11 |
| `iniciar_software.bat` | Força DirectX 11 WARP pela CPU |
| `iniciar_directx12.bat` | Força DirectX 12 |
| `iniciar_vulkan.bat` | Força Vulkan |
| `iniciar_opengl.bat` | Força OpenGL |
| `modo_seguro.bat` | Diagnóstico sem gravar alterações na configuração local |

O modo seguro desativa atalhos globais, carregamento online inicial e telemetria. Os logs de inicialização ficam em:

```text
%LOCALAPPDATA%\nanoMIDIPlayer\logs\startup.log
```

</details>

<details>
<summary><b>🐧 Linux e macOS</b></summary>

<br>

O projeto também possui instruções de compilação para Linux e macOS. A compatibilidade com dispositivos MIDI, automação de teclado e sistemas gráficos precisa ser validada em cada plataforma.

Leia o [guia de compilação e limitações](docs/BUILD-AND-LIMITATIONS.md).

</details>

## 📂 Por dentro do código

```text
nanoMIDIPlayer-rust/
├── src/                 # Interface, motor MIDI e integração nativa
├── assets/              # Ícones, temas e configurações padrão
├── vendor/              # Renderizador DirectX 11 adaptado
├── scripts/             # Compilação e benchmarks
├── tests/               # Testes de regressão e fixtures MIDI
├── docs/                # Documentação, histórico e créditos
├── .github/workflows/   # Build e testes automatizados
├── Cargo.toml
├── Cargo.lock
└── compilar.bat
```

### Testes

```sh
cargo test --locked --all-targets
cargo build --release --locked
```

A revisão R6 passou nos 22 testes automatizados no Windows x64. A validação em diferentes GPUs e a equivalência completa com o aplicativo original ainda exigem testes adicionais. Consulte a [documentação de validação](docs/VALIDACAO.md).

### Seus dados ficam separados do código

As configurações, temas ativos e arquivos MIDI baixados ficam em `Documents/nanoMIDIPlayer`. Faça um backup antes de substituir uma instalação existente. A opção `sendTelemetry` da configuração permite desativar a telemetria.

## 🤝 Quer contribuir?

Encontrou algum erro, tem uma ideia ou conseguiu rodar o aplicativo em uma máquina bem antiga? Sua experiência ajuda a tornar este projeto melhor.

Abra uma [issue](https://github.com/bomdiaaoba4-web/nanoMIDIPlayer-rust/issues) contando o que aconteceu, qual é o seu sistema e qual GPU está usando. Melhorias e pull requests também são bem-vindos.

## 💜 Créditos e licença

Este projeto é um port independente de [**nanoMIDIPlayer, de NotHammer043**](https://github.com/NotHammer043/nanoMIDIPlayer), baseado na versão original v11.69.679 (revisão `a093d1e4dd52682f5a9ba9dc3afb07a0c76ec814`).

O trabalho original, os recursos visuais e as contribuições da comunidade são parte importante deste projeto. Consulte os [créditos originais](docs/README-original.md) e o [arquivo de informações](assets/INFO.md).

Distribuído sob a licença [GPL-3.0-or-later](LICENSE). As dependências de terceiros mantêm suas respectivas licenças.

---

<div align="center">

  <img src="assets/icons/integrated/icon.png" alt="" width="40" />

  **Mais música, menos peso.**

  Se o projeto foi útil para você, considere deixar uma ⭐ no repositório.

</div>
