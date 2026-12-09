# nanoMIDIPlayer — hotfix gráfico R2 para Windows

Port independente em Rust do arquivo `nanoMIDIPlayer-main.zip`, versão original `v11.69.679`, revisão `a093d1e4dd52682f5a9ba9dc3afb07a0c76ec814`.

**Status: hotfix de código-fonte, revisado estaticamente, ainda não compilado ou homologado neste ambiente.** O `Cargo.zip` enviado estava sem `assets/`; os 51 arquivos de recursos foram recuperados do pacote Rust anterior e seus SHA-256 conferidos com o inventário histórico. O `Cargo.lock` anterior foi mantido como base; o primeiro `cargo check` resolve as novas dependências gráficas antes das etapas com `--locked`. Não há Python no aplicativo; é necessário Rust estável e dependências nativas para compilar. Não há executável pré-compilado neste ZIP. Consulte `docs/HOTFIX.md` para as alterações e limitações.

## Compilar

Requer Rust estável atual, Cargo, acesso ao crates.io, compilador/linker nativo e sistema gráfico. Consulte a documentação de instalação do Rust em https://rustup.rs. O primeiro build baixa as crates especificadas no `Cargo.toml`. Para builds posteriores reproduzíveis, mantenha o `Cargo.lock` que o Cargo gerar.

### Windows 10/11

1. Instale Rust estável (toolchain MSVC) e Visual Studio Build Tools com o workload Desktop development with C++ e Windows SDK.
2. Extraia **todo** o ZIP em uma pasta nova. Não copie só `Cargo.toml` e `src/`.
3. Execute `compilar.bat`. Ele valida os recursos, faz `cargo check`, executa os testes, compila em release e copia o executável para `nanoMIDIPlayer.exe` na pasta do projeto. A saída é registrada em `compilacao.log`.
4. Execute `iniciar.bat` ou `nanoMIDIPlayer.exe`. Para compilar e abrir em uma só operação, use `compilar.bat --run`.
5. `iniciar.bat` escolhe o renderizador automaticamente; para forçar um backend, use `iniciar_directx.bat`, `iniciar_vulkan.bat` ou `iniciar_opengl.bat`. Se o app não abrir, use `modo_seguro.bat` (ou `iniciar.bat --safe-mode`). Ele ignora a configuração e tema locais, não salva alterações e desativa hotkeys globais, carregamento online inicial e telemetria. O log de inicialização fica em `%LOCALAPPDATA%\nanoMIDIPlayer\logs\startup.log`.

Faça backup da pasta de dados anterior antes de experimentar o port; o modo seguro não apaga seus dados. O hotfix gráfico R2 usa DirectX 12 primeiro no Windows, tenta Vulkan e depois OpenGL em novos processos se a inicialização gráfica falhar. Veja `docs/HOTFIX-GRAFICO-R2.md` para detalhes e opções de diagnóstico. Para erros de versão mínima de Rust, rode `rustup update stable`.

### Linux (Debian/Ubuntu)

Em uma sessão gráfica X11, instale os pacotes de desenvolvimento necessários (nomes podem variar conforme a distribuição):

```sh
sudo apt-get update
sudo apt-get install build-essential pkg-config libasound2-dev libxdo-dev libx11-dev libxtst-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev libdbus-1-dev
cargo test --all-targets
cargo build --release
./target/release/nanomidiplayer-rust
```

ALSA sequencer e permissões de MIDI são necessários para dispositivos reais. O modo `keyboard` usa `/dev/uinput`, se disponível e autorizado pelo administrador; o modo `pynput` usa Enigo. Não execute como root apenas para contornar permissões; configure acesso específico a uinput. Wayland pode limitar hotkeys globais e automação. A disponibilidade é dependente da sessão e do backend.

### macOS

```sh
xcode-select --install
cargo test --all-targets
cargo build --release
./target/release/nanomidiplayer-rust
```

Autorize Acessibilidade e Monitoramento de Entrada nas configurações de privacidade quando necessário. A detecção automática e o comportamento específico do backend original do macOS ainda não foram reproduzidos integralmente. Não há pacote DMG assinado.

### CI e manutenção

O workflow `.github/workflows/build.yml` recuperado define uma matriz Windows/Linux/macOS para testar e compilar. Ele não foi executado nesta entrega. Antes de distribuir, execute `cargo fmt`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings` e os testes de hardware descritos em `docs/VALIDACAO.md`. O primeiro build pode exigir ajustes de API/versões; o lockfile fornecido pelo usuário foi mantido, mas não foi possível validar sua resolução aqui. Para distribuição offline, depois de resolver e testar as dependências, use `cargo vendor vendor` e a configuração `.cargo/config.toml` sugerida pelo próprio Cargo, arquivando também `Cargo.lock` e `vendor/`.

## Arquitetura

- `src/midi.rs`: parsing de SMF, ordenação de eventos e tempos por mapa de tempo, incluindo SMPTE.
- `src/engine.rs`: tradutor de piano/bateria, ownership de teclas, worker de reprodução e entrada MIDI, pause/stop/speed, release e timers por deadline.
- `src/keyboard.rs`: injeção nativa via Enigo, Linux uinput e Windows user32, sem módulos Python.
- `src/config.rs`: formato de configuração compatível, merge de defaults e persistência por arquivo temporário.
- `src/online.rs`: integração HTTP com nanoMIDI, limite de respostas, validação de downloads e telemetry.
- `src/main.rs`: GUI eframe/egui, navegação, controles, temas, dispositivos, Hub, hotkeys e configurações.
- `assets/`: ícones, JSON de tema e configuração do projeto original, copiados sem alterar os bytes; incluídos no executável em tempo de build quando usados.
- `tests/`: testes de regressão e fixtures calculadas com Mido e com o código original (não requerem Python para executar).
- `docs/`: inventário original, validação, limitações e evidência de ambiente.

A configuração usa `~/Documents/nanoMIDIPlayer/config.json`, e o tema usa `~/Documents/nanoMIDIPlayer/assets/activeTheme.json`. Downloads vão para `Midis/` e logs para `logs/` dentro da pasta. **Faça backup de toda a pasta antes de testar o port**, para preservar a instalação original. A configuração inclui a chave original `sendTelemetry`; desabilite-a no JSON antes de abrir o aplicativo se não desejar pings ao serviço original.

## Limites e diferenças

Leia `docs/VALIDACAO.md`. O toolkit da interface foi alterado, e o comportamento visual e os backends nativos precisam de revisão. Não há instalador/updater executando a release Python original, pois isso substituiria o port por Python. A consulta de atualizações abre a página oficial apenas mediante ação do usuário. Nenhuma alegação de equivalência integral, desempenho medido ou eliminação comprovada de vazamentos é feita.

## Licença

A licença GPL-3.0 do projeto original foi preservada em `LICENSE`. Autores e contribuições originais estão no `docs/README-original.md` e no conteúdo original `assets/INFO.md`. O código de migração é distribuído sob GPL-3.0-or-later, conforme manifesto. Bibliotecas de terceiros conservam as respectivas licenças; obtenha-as e audite-as junto com as dependências resolvidas do Cargo antes de redistribuir binários.

### R5 - hardware Direct3D 11
On Windows the automatic renderer tries Direct3D 11 hardware first (feature level 10.0+), then DX12, Vulkan and OpenGL. This keeps the egui interface and MIDI engine and avoids the CPU-only WARP device on older integrated GPUs. Use iniciar_directx.bat or iniciar_directx11.bat for DX11; iniciar_directx12.bat preserves the previous DX12 option. The vendored egui-directx11 renderer contains SM4-compatible shaders and its upstream licenses. No system drivers were installed or modified.
