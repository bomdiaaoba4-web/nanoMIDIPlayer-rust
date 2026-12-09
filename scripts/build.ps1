param([switch]$Run)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location -LiteralPath $root
$log = Join-Path $root 'compilacao.log'
Set-Content -LiteralPath $log -Encoding UTF8 -Value "nanoMIDIPlayer build - $(Get-Date -Format o)"
function Note([string]$message) { Write-Host $message; Add-Content -LiteralPath $log -Value $message -Encoding UTF8 }
function Invoke-Cargo([string[]]$CargoArgs) {
    Note ('cargo ' + ($CargoArgs -join ' '))
    # Native tools write progress to stderr; do not interpret it as a terminating PS error.
    $previous = $ErrorActionPreference
    try {
        $ErrorActionPreference = 'Continue'
        & cargo @CargoArgs 2>&1 | ForEach-Object { $line = $_.ToString(); Write-Host $line; $line } | Out-File -LiteralPath $log -Append -Encoding UTF8
        $code = $LASTEXITCODE
    } finally { $ErrorActionPreference = $previous }
    if ($code -ne 0) { throw "Cargo failed (exit $code). See compilacao.log." }
}
try {
    $cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
    if (Test-Path -LiteralPath $cargoBin) { $env:Path = "$cargoBin;$env:Path" }
    if (!(Get-Command cargo -ErrorAction SilentlyContinue) -or !(Get-Command rustc -ErrorAction SilentlyContinue)) {
        throw 'Rust/Cargo missing. Install Rust stable MSVC from https://rustup.rs/ and the Visual Studio C++ Build Tools / Windows SDK.'
    }
    $required = @('Cargo.toml','Cargo.lock','assets/defaultConfig.json','assets/defaultTheme.json','assets/activeTheme.json','assets/INFO-offline.md','assets/icons/integrated/icon.png','assets/themes/dark.json','assets/themes/discord.json','assets/themes/forest.json','assets/themes/halloween.json','assets/themes/light.json','assets/themes/oceanic.json','assets/themes/redvelvet.json')
    foreach ($file in $required) { if (!(Test-Path -LiteralPath (Join-Path $root $file) -PathType Leaf)) { throw "Missing $file. Extract the entire corrected ZIP, not just the source files." } }
    $rustVersion = & rustc --version
    if ($LASTEXITCODE -ne 0) { throw 'rustc failed.' }
    Note $rustVersion
    Note (& cargo --version)
    $rustDetails = & rustc -vV
    if ($LASTEXITCODE -ne 0) { throw 'rustc -vV failed.' }
    $hostLine = $rustDetails | Where-Object { $_ -match '^host: ' } | Select-Object -First 1
    if (!$hostLine) { throw 'Could not detect Rust host target.' }
    $triple = $hostLine.Substring(6).Trim()
    if ($triple -notmatch 'windows') { throw "Windows Rust target required: $triple" }
    if ($triple -notmatch 'msvc$') { Note 'Warning: MSVC is recommended on Windows.' }
    $targetDir = Join-Path $root 'target'
    $targetArgs = @('--target', $triple, '--target-dir', $targetDir)
    $lockedArgs = $targetArgs + @('--locked')
    Note '[1/3] Resolving graphics dependencies and checking the project (Cargo.lock may be updated)...'
    Invoke-Cargo -CargoArgs (@('check','--all-targets') + $targetArgs)
    Note '[2/3] Running regression tests...'
    Invoke-Cargo -CargoArgs (@('test','--all-targets') + $lockedArgs)
    Note '[3/3] Building release...'
    Invoke-Cargo -CargoArgs (@('build','--release') + $lockedArgs)
    $built = Join-Path $targetDir "$triple\release\nanomidiplayer-rust.exe"
    if (!(Test-Path -LiteralPath $built -PathType Leaf)) { throw "Build did not produce $built" }
    $exe = Join-Path $root 'nanoMIDIPlayer.exe'
    Copy-Item -LiteralPath $built -Destination $exe -Force
    Note "SUCCESS: $exe"
    Note 'Run iniciar.bat (automatic DirectX 11 / DirectX 12 / Vulkan / OpenGL selection). Use modo_seguro.bat for configuration diagnostics.'
    if ($Run) { & (Join-Path $root 'iniciar.bat'); exit $LASTEXITCODE }
    exit 0
} catch {
    Note ('ERROR: ' + $_.Exception.Message)
    Note 'If you see MSRV/rust-version errors, run rustup update stable. For linker errors, install the Visual Studio Desktop development with C++ workload and Windows SDK.'
    Note "Full log: $log"
    exit 1
}
