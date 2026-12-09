# nanoMIDIPlayer (Rust)

Port independente em Rust do nanoMIDIPlayer original v11.69.679 (revisao a093d1e4dd52682f5a9ba9dc3afb07a0c76ec814), sem dependencia de Python em tempo de execucao.

## Recursos

- Reproducao de MIDI e entrada/saida MIDI, controles de velocidade e pausa.
- Automacao de teclado, atalhos globais, temas e interface egui.
- Integracao com o Hub original.
- Renderizadores DirectX 11/12, Vulkan e OpenGL no Windows; selecao automatica.
- DirectX 11 por hardware (feature level 10.0+) como primeira escolha, com DirectX 11 WARP (CPU) como alternativa quando a GPU/driver nao funciona. DX12/Vulkan/OpenGL permanecem como alternativas finais. O modo WARP limita a interface a 20 FPS e preserva o motor MIDI independente.

## Windows 10/11

Instale Rust stable MSVC (https://rustup.rs/) e Visual Studio Build Tools com Desktop development with C++ e Windows SDK. Clone o repositorio inteiro ou extraia o ZIP do codigo-fonte.

Execute **compilar.bat** para verificar, testar e gerar nanoMIDIPlayer.exe. Depois execute **iniciar.bat**. Use compilar.bat --run para compilar e abrir.

| Script | Funcao |
| --- | --- |
| iniciar.bat | Selecao automatica |
| iniciar_directx11.bat | DirectX 11 hardware |
| iniciar_software.bat | DirectX 11 WARP (CPU) |
| iniciar_directx.bat | Alias DirectX 11 |
| iniciar_directx12.bat | DirectX 12 |
| iniciar_vulkan.bat | Vulkan |
| iniciar_opengl.bat | OpenGL |
| modo_seguro.bat | Diagnostico sem gravar configuracoes locais |

O modo seguro desativa hotkeys globais, carregamento online inicial e telemetria. O log de inicializacao fica em %LOCALAPPDATA%/nanoMIDIPlayer/logs/startup.log.

## Linux e macOS

Consulte [a documentacao de compilacao e limitacoes](docs/BUILD-AND-LIMITATIONS.md). A compatibilidade real de hardware precisa ser validada em cada plataforma.

## Estrutura

- src/: aplicativo, interface, renderizadores e motor MIDI.
- assets/: temas, icones e configuracoes padrao.
- scripts/: compilacao e benchmarks.
- tests/: testes de regressao e arquivos MIDI de teste.
- vendor/egui-directx11/: dependencia modificada localmente, incluindo shaders e licencas.
- docs/: documentacao, historico e creditos originais.
- .github/workflows/: automacao de build e testes.

## Dados locais

Configuracoes, temas ativos e MIDIs baixados sao armazenados na pasta Documents/nanoMIDIPlayer. Faca backup antes de substituir uma instalacao. A configuracao original sendTelemetry permite desativar a telemetria.

## Validacao

Os testes podem ser executados com cargo test --locked --all-targets. O workflow do GitHub inclui Windows, Linux e macOS. Nao se afirma equivalencia integral com o aplicativo Python nem homologacao de todos os dispositivos. Veja [validacao](docs/VALIDACAO.md).

## Licenca e creditos

GPL-3.0-or-later, conforme LICENSE. Creditos e contribuicoes originais: [README original](docs/README-original.md) e [INFO original](assets/INFO.md). Dependencias de terceiros preservam suas respectivas licencas.