# Hotfix R2: inicialização gráfica no Windows

## Erro reportado

`Glutin(Error { raw_code: None, raw_os_message: None, kind: NotSupported("Extension to create ES context with wgl is not present") })`

A revisão anterior habilitava somente `eframe/glow`; o erro ocorre na criação do contexto OpenGL/WGL, antes da inicialização da interface. O modo seguro anterior não trocava o renderizador. R2 mantém o código da interface e dos motores MIDI e adiciona caminhos gráficos alternativos.

## Instalação

1. Extraia o ZIP completo em uma pasta nova. Não reutilize o executável da versão anterior.
2. Execute `compilar.bat`, que resolve as novas dependências, atualiza o lockfile quando necessário, executa `cargo check`, `cargo test` e compila em release. A primeira resolução pode exigir conexão ao crates.io. As fases de teste e release usam `--locked` após a resolução inicial.
3. Abra `iniciar.bat` ou o novo `nanoMIDIPlayer.exe`.

## Mudanças

- `eframe` 0.29.1 com `wgpu` e `glow`; `wgpu` 22.1.0 com a feature `dx12` habilitada explicitamente no Windows.
- O modo automático do Windows tenta DirectX 12, Vulkan e OpenGL (Glow) nesta ordem. Cada tentativa gráfica é isolada em outro processo, pois o event loop do winit não deve ser recriado no mesmo processo.
- O fallback ocorre quando a tentativa retorna erro ou pânico capturado antes de entrar no construtor do aplicativo. Falhas posteriores à criação não provocam reinicialização automática, para não repetir efeitos sobre configurações, teclas ou dispositivos. Abortos nativos de driver não são necessariamente capturáveis; use a seleção manual se houver uma falha desse tipo.
- O modo seguro mantém a escolha automática de backend, preservando a política anterior de não salvar a configuração e evitar funções de rede e hotkeys globais.
- O log registra cada backend tentado, o adaptador escolhido para WGPU (nome, backend, tipo e driver quando fornecidos) e avisos/erros gráficos. Há limite de avisos por tentativa para evitar crescimento excessivo.
- Os renderizadores WGPU solicitam limites downlevel para a interface 2D. A disponibilidade de DirectX/Vulkan/OpenGL continua dependendo da máquina e do driver; este hotfix não instala drivers, não implementa rasterização por CPU independente e não garante funcionamento em uma máquina virtual sem adaptador compatível.
- A seleção padrão em Linux/macOS continua OpenGL, como na revisão anterior.

## Seleção manual

| Arquivo | Modo |
| --- | --- |
| `iniciar.bat` | Automático: DX12, Vulkan, OpenGL |
| `iniciar_directx.bat` | Somente DirectX 12 |
| `iniciar_vulkan.bat` | Somente Vulkan |
| `iniciar_opengl.bat` | Somente OpenGL |
| `modo_seguro.bat` | Automático, sem configurações locais |

Também é possível combinar opções: `iniciar.bat --renderer=vulkan --safe-mode --debug`.

## Diagnóstico

Se todas as opções falharem, abra `%LOCALAPPDATA%\nanoMIDIPlayer\logs\startup.log` e procure as entradas após `graphics hotfix R2`. Envie esse log e `compilacao.log` se a compilação falhar. Use drivers oficiais do fabricante. Em sessão remota ou máquina virtual, teste uma sessão local ou a aceleração gráfica suportada pelo host. Não apague os dados do aplicativo nem baixe DLLs avulsas de sites não oficiais.

## Validação e limites

A inspeção foi feita contra as APIs publicadas de eframe/egui-wgpu 0.29.1 e wgpu 22.1.0. Os testes de seleção de backend foram adicionados ao código; serão executados por `compilar.bat`. O ambiente de edição não dispõe de Cargo/rustc e não consegue acessar crates.io: compilação, testes Rust e inicialização real dos renderizadores ainda não foram executados aqui. Não há executável pré-compilado. O arquivo `Cargo.lock` anterior é uma base para a primeira resolução do Cargo, não um lockfile revalidado de R2.

Referências técnicas:
- https://github.com/emilk/egui/blob/0.29.1/crates/eframe/src/epi.rs
- https://github.com/emilk/egui/blob/0.29.1/crates/egui-wgpu/src/lib.rs
- https://github.com/gfx-rs/wgpu/blob/v22.1.0/wgpu/Cargo.toml
