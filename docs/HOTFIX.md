# Hotfix de inicialização e estabilidade

## Diagnóstico

O arquivo Cargo.zip tinha 25 arquivos e nenhuma entrada `assets/`. O compilador encontraria referências ausentes por `include_str!`/`include_bytes!`: configuração, temas, ícone e texto offline. A pasta de recursos e o workflow foram recuperados de `nanoMIDIPlayer-rust-prevalidacao.zip`, versão anterior do port, não reconstruídos. Os 51 recursos listados no inventário anterior foram conferidos por SHA-256.

## Mudanças

- Inicialização: leitura de MIDI previamente selecionado fora da thread de interface, reparo de tipos JSON inválidos, fallback de tema, backup de config inválida, proteção contra sobrescrita se o backup falhar; leitura com limite de tamanho.
- Diagnóstico: modo seguro sem configuração/tema locais, hotkeys globais, carregamento online inicial ou telemetria; gravação do startup.log em LOCALAPPDATA (TEMP fora do Windows); captura de pânico e exibição de mensagem de erro no Windows. Modo seguro não corrige drivers OpenGL ou dependências nativas ausentes.
- Motor: note-off associado ao note-on que o originou, inclusive com alteração de mapa/pitch e falha aleatória; sustain restrito a CC64 e agregado por canal; liberação no ponto de corte; controle de parada acessível mesmo mudando de aba; prevenção de duas sessões simultâneas disputando teclas; comandos processados entre eventos densos; fila limitada para relatórios visuais (logs visuais podem ser descartados sob sobrecarga; erros e finalização permanecem em canal separado).
- Teclado Windows: backend keyboard usa SendInput com scan code e informa falha de injeção; a alternativa Enigo permanece. Não há garantia de que jogos aceitem input sintético.
- Rede/arquivos: rejeição de nomes de arquivo inválidos e dispositivos reservados; limites de leitura de MIDI/JSON e decodificação de imagens; arquivos temporários únicos e limpeza se a gravação falhar.
- Windows: compilar.bat, iniciar.bat, modo_seguro.bat; compilacao.log registra a saída do Cargo; mantém Cargo.lock enviado, força o alvo host e copia o binário release para a raiz após compilação bem-sucedida.

## Validação e limites

O ambiente Linux não contém cargo/rustc nem acesso de rede do container para obtê-los. Não foi possível executar Rust, Cargo, PowerShell/Windows ou testar GUI, MIDI físico e injeção de teclas. As alterações foram revisadas estaticamente e os recursos foram comparados aos hashes registrados. Os testes Rust (incluindo regressões novas) são executados por compilar.bat no Windows e pelo workflow CI, mas **não foram executados aqui**. O port original continua não homologado quanto à equivalência funcional/visual ao Python; este hotfix não afirma corrigir todos os bugs possíveis nem substitui a validação com hardware.

## Se ainda falhar

- Erro de build: envie `compilacao.log` completo.
- Erro ao abrir: execute `modo_seguro.bat`; envie `%LOCALAPPDATA%\nanoMIDIPlayer\logs\startup.log`. Se não houver arquivo, anote o código de saída mostrado em iniciar.bat e eventual mensagem do Windows. Falhas do carregador do Windows podem acontecer antes de o Rust iniciar.
- Erro de reprodução: abra Settings > Open Debug Console; os logs de execução também estão na pasta Documents/nanoMIDIPlayer/logs. Não envie dados pessoais desnecessários.
