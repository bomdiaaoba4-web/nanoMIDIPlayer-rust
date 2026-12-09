# Relatório de migração e validação

**Resultado da entrega:** implementação inicial substancial, com arquivos-fonte e testes, mas não completa nem validada como equivalente. Não use em produção antes de compilar e homologar. Nenhum percentual de equivalência ou ganho de performance foi medido.

## Rastreabilidade de funcionalidades

| Componente original | Implementação neste pacote | Situação |
|---|---|---|
| main.py e telas CTk | GUI egui, navegação, janela 600×560, seis telas e permissões macOS, tema e ícones originais | Reimplementada visualmente; geometria, estados, animações e renderização de widgets não são idênticos. Sem comparação de screenshots. Splash de inicialização original não portado. |
| MIDI Player (.mid/.midi) | midly + worker monotônico, velocidade 1–500%, pause, stop, loop, timeline, histórico | Código implementado; testes de tempo preparados, não executados. Diferenças possíveis em SMF malformados, mensagens não-nota e estados limites. |
| 61/88 teclas, velocity, sustain, pitch/transpose, no doubles, limite de dedos | Tradução baseada nos mesmos mapas e opções JSON | Testes dos mapas e velocity preparados. Não homologado com jogos/aplicativos de destino. A saída MIDI conserva a peculiaridade do filtro de pitch/transpose do original (offset avalia faixa, nota transmitida não recebe o offset normal). |
| Drums Player | 21 mapeamentos originais, timers de duração, loop, pause e speed | Testes preparados. Não executado. |
| MIDI output | midir, abertura de porta, envio de note/control, velocity e soltura no encerramento | Sem dispositivo real para validar. Não é uma implementação byte a byte de todos os detalhes originais. |
| MIDI input e piano | midir, fila de entrada limitada, tradução, visualização de notas ativas | Não validado com hardware. No original, o piano também reage ao clique do mouse; não foi implementado nesta entrega. |
| Backends keyboard/pynput | Windows Enigo/User32; Linux Enigo/uinput; macOS Enigo | Substituição nativa necessária para remover Python. Mapeamento exato de layouts não-US, permissões e diferenças específicas dos módulos não certificados; seleção no macOS não reproduz dois backends distintos. |
| Configuração | JSON original, merge de defaults, backup de arquivo inválido, gravação por arquivo temporário, opções e edição de mapas | Formato preservado, sem testes de migração em instalações reais. Algumas validações originais e estados habilitado/desabilitado dos controles diferem. |
| Hotkeys | Registro global, F1–F12, letras, números e teclas comuns; edição | Sem testes de captura global, permissões e teclas fora da lista. Não reproduz todos os modos de captura originais. |
| MIDI Hub | Mesma URL de catálogo/download/capas, pesquisa, ordenação, paginação, seleção automática do arquivo | Implementado, mas não testado contra servidor real. Layout e carregamento diferentes. |
| Temas | 7 temas embutidos, importação JSON, ícones base64, API de tema | Recursos idênticos por SHA-256. Não há identidade visual de todos os campos; descoberta de temas customizados por diretório e reinicialização original não reproduzidas. |
| Info | Fetch do INFO.md original com fallback offline; renderização Markdown básica e links | HTML/CSS, tabelas, SVG/emoji e imagens embutidas não reproduzidos fielmente. |
| Tooltips, topmost, console, timestamp, telemetria | Tooltips em parte dos controles, opções e console/logs, ping original | Tooltips e console/debug têm renderização diferente. Telemetria não testada. |
| Permissões macOS | Abertura das configurações de privacidade | Falta verificação automática de status e reprodução exata da tela de permissão. |
| Updater/bootstrapper | Consulta de versão, alerta e link para releases | Bootstrapper original e atualização automática não migrados. A URL upstream baixa um programa Python, o que violaria a exigência de manter uma instalação Rust. Seria necessário publicar e assinar releases Rust com um endpoint próprio. |
| Empacotamento | Cargo, scripts e workflow de CI para os três SO | Sem Cargo.lock resolvido, vendor ou binários; sem DMG, assinatura ou instaladores nativos. |

## Otimizações de arquitetura (não são benchmarks)

- Um worker proprietário de cada playback e respectivas teclas/conexões, evitando acesso concorrente ao mesmo estado interno.
- Agendamento por tempo monotônico e `recv_timeout`; não cria uma thread para cada nota ou timer. Hold deadlines são expurgados na própria thread.
- Estados de teclas e notas mantidos em mapas/sets; limpeza por RAII no término do worker, inclusive em erros.
- Entrada MIDI com fila limitada e parada de segurança em overflow, em vez de perder silenciosamente note-off. Eventos de interface ainda usam canais sem limite rígido e exigem medição sob carga.
- Limites de tamanho para arquivos MIDI e respostas HTTP; verificação de nomes de downloads e parsing do MIDI antes de persistir.
- Fontes de sistema, recursos embutidos, cache de capas limitado e escrita de configuração agrupada. LTO fino no perfil release.

Essas medidas são escolhas de projeto, não prova de menor RAM/CPU, ausência de drift, segurança absoluta ou ausência de vazamentos. Algumas escolhas introduzem diferenças em relação ao original (ex.: rejeitar arquivos acima de 128 MiB ou de duração acima de sete dias; rejeitar nomes remotos inválidos).

## Verificações efetivamente realizadas

1. Extração do ZIP fornecido, leitura do manifesto de dependências, classes/telas e módulos de tradução. Inventário de todos os arquivos Python via AST (`inventario-original.md`).
2. Comparação byte a byte de recursos, licença e temas com o original (manifesto SHA-256 em `static-validation.md`).
3. Parsing de JSON e TOML e checagem lexical dos delimitadores Rust. Não substitui compilador.
4. Geração e leitura de dois arquivos MIDI de referência usando Mido; durações e bytes de eventos registrados em `tests/fixtures/expected_mido.json`.
5. Execução isolada da função pura `findVelocityKey` original (extraída via AST, sem iniciar o aplicativo) para todos os valores de 0 a 127, gerando `velocity_reference.json`.
6. Tentativas de localizar `rustc` e `cargo` e de acessar os servidores oficiais; falharam. Veja `toolchain-validation.txt`.

**Não realizados:** compilação, Cargo tests, lint, execução do programa Rust, testes da interface Python/Rust lado a lado, hardware MIDI, serviços online, Windows/macOS, benchmark, stress test e profiling. Dependências podem precisar de ajuste de versão ou API. O código e os testes estão entregues para serem usados em um ambiente com Rust, não são resultados de testes já aprovados.

## Protocolo de homologação restante

1. Fazer backup de `Documents/nanoMIDIPlayer`. Compilar em todas as plataformas do workflow. Guardar logs, versões exatas e `Cargo.lock`. Executar testes Rust e resolver eventuais falhas.
2. Reproduzir a mesma matriz de configurações em ambas as aplicações, com a mesma escala DPI, fontes instaladas e temas. Capturar imagens de todas as páginas, menus, estados de playback/pause/stop, hover e disabled. Comparar pixels e layout; corrigir diferenças e repetir.
3. Usar um teclado virtual seguro e portas MIDI loopback (por exemplo ALSA, IAC ou ferramenta equivalente no Windows). Registrar bytes e tempos de envio para cada combinação de nota 0–127, canal, velocity, pitch/transpose, sustain, noDoubles, hold length e finger limit. Testar chord overlap, note-on velocity 0, mudança de tempo, mudança de velocidade, pause, release, loop e stop.
4. Verificar captura e edição de hotkeys, foco de janela, múltiplas páginas, permissões e encerramento durante reprodução. Testar layouts de teclado US, ABNT2 e layouts locais em plataformas de destino.
5. Validar endpoints online, respostas vazias, erros HTTP, falta de rede, download truncado, temas customizados, paginação, recuperação de configuração e opt-out de telemetria.
6. Medir tempo de inicialização, latência, jitter, uso de CPU/RAM e threads com os mesmos MIDIs, hardware e condições, com várias repetições. Incluir casos de arquivos grandes e longas sessões de loop. Verificar release de teclas/portas e estabilidade após 1000 ciclos start/stop. Usar ferramentas de profiling específicas do SO.
7. Implementar as lacunas explicitadas na tabela, produzir releases Rust assinadas e um canal de atualização próprio, validar empacotamento e repetir a homologação. Só então afirmar equivalência integral.
