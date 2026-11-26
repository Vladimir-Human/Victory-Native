param(
    [Parameter(Mandatory)][string]$Exe,
    [switch]$PrepararPipelines,
    [switch]$DiagnosticoStreaming,
    [switch]$InterioresClaros,
    [switch]$ReduzirNevoa,
    [switch]$MedirLuz,
    [switch]$Desempenho,
    [string]$PastaCacheTexturas,
    [switch]$RastrearArquivos,
    [switch]$ModoHDD
)

$ErrorActionPreference = 'Stop'
if (Get-Process -Name victory -ErrorAction SilentlyContinue | Where-Object MainWindowTitle) {
    throw 'Feche a janela do Victory antes de abrir outra sessao ou preparar pipelines.'
}

if ($PrepararPipelines) {
    $previousAdapter = $env:VICTORY_D3D12_ADAPTER
    $env:VICTORY_D3D12_ADAPTER = 'RX 6600 XT'
    Push-Location (Join-Path $PSScriptRoot '..')
    try {
        & '.\target\diag\victory.exe' warm --used --jobs 2
    } finally {
        Pop-Location
        $env:VICTORY_D3D12_ADAPTER = $previousAdapter
    }
    exit $LASTEXITCODE
}

$settings = @{
    VICTORY_D3D12_ADAPTER = 'RX 6600 XT'
    VICTORY_OUTPUT = '1920x1080'
    VICTORY_RELAY = '0'
    VICTORY_RELAY_COPY = '0'
    VICTORY_PIPELINE_BOOK = '1'
    # Use frame time to retry texture mappings, even when the title runs at 3 FPS.
    VICTORY_TEXTURE_LOOK_MS = '2000'
}
$graphicsPath = Join-Path (Split-Path -Parent $PSScriptRoot) 'graficos.json'
$graphics = $null
if (Test-Path -LiteralPath $graphicsPath -PathType Leaf) {
    try {
        $graphics = Get-Content -LiteralPath $graphicsPath -Raw | ConvertFrom-Json
    } catch {
        Write-Warning 'O arquivo graficos.json nao pode ser lido. Usando os padroes.'
    }
}
$launch = @{ Exe = $Exe; Safe = $true; More = $settings }
if ($graphics.ray_tracing -is [bool] -and $graphics.ray_tracing) {
    $launch.RayTracing = $true
}
if ($Desempenho -or ($graphics.preset -eq 'series-s' -and -not $PSBoundParameters.ContainsKey('Desempenho'))) {
    $launch.ConsoleProfile = 'series-s'
    # Use the title's own 1080p setup in the Series S profile.
    $settings.Remove('VICTORY_OUTPUT')
    $settings.VICTORY_WINDOW_MAX = '1920x1080'
}
$savedInteriors = $graphics.brighter_interiors -is [bool] -and $graphics.brighter_interiors
if (-not $launch.RayTracing -and ($InterioresClaros -or ($savedInteriors -and -not $PSBoundParameters.ContainsKey('InterioresClaros')))) {
    $settings.VICTORY_AMBIENT_MIN = '0.03'
}
if ($ReduzirNevoa) {
    $settings.VICTORY_AMBIENT_AIR = '1'
}
if ($PastaCacheTexturas) {
    if (-not [IO.Path]::IsPathRooted($PastaCacheTexturas)) {
        throw 'Informe um caminho absoluto para o cache de texturas.'
    }
    $cache = New-Item -Path $PastaCacheTexturas -ItemType Directory -Force
    $settings.VICTORY_TEXTURE_STORE = $cache.FullName
    Write-Host "Cache de texturas em $($cache.FullName)"
}
if ($ModoHDD) {
    # Six readers were faster than four in the scattered-read test on this HDD.
    $settings.VICTORY_DSTORAGE_WORKERS = '6'
    $launch.Build = 'diag-hdd'
}
if ($DiagnosticoStreaming) {
    $launch.Build = 'diag-capture'
}

$launcher = Join-Path $PSScriptRoot 'play.ps1'
$panel = Join-Path $PSScriptRoot 'painel-graficos.ps1'
$panelBuild = if ($launch.Build) { $launch.Build } else { 'diag' }
$panelPreset = if ($launch.ConsoleProfile) { $launch.ConsoleProfile } else { 'series-x' }
$panelExe = Join-Path (Split-Path -Parent $PSScriptRoot) "target\$panelBuild\victory.exe"
if (Test-Path -LiteralPath $panel) {
    try {
        $winps = Join-Path $env:WINDIR 'System32\WindowsPowerShell\v1.0\powershell.exe'
        $panelArgs = @('-NoProfile', '-STA', '-File', ('"{0}"' -f $panel),
            '-GameExecutable', ('"{0}"' -f $panelExe), '-CurrentPreset', $panelPreset)
        Start-Process -FilePath $winps -ArgumentList $panelArgs -WindowStyle Hidden
        Write-Host "F10 abre o painel de gr$([char]0xe1)ficos do Victory."
    } catch {
        Write-Warning "O painel de gr$([char]0xe1)ficos nao iniciou."
    }
}
if ($DiagnosticoStreaming -or $MedirLuz -or $RastrearArquivos) {
    $logDir = Join-Path (Split-Path -Parent $PSScriptRoot) 'logs'
    $null = New-Item -Path $logDir -ItemType Directory -Force
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss-fff'
    $log = Join-Path $logDir "sessao-$stamp.log"
    $settings.VICTORY_LOG = 'warn,victory_hle::modules::dstorage=info,victory_gpu::host=info,victory_gpu::pipeline::library=info,victory_gpu::ambient=info'
    if ($DiagnosticoStreaming) {
        $capture = Join-Path $logDir "quadro-$stamp"
        $null = New-Item -Path $capture -ItemType Directory
        $settings.VICTORY_CAPTURE = $capture
        $settings.VICTORY_CAPTURE_MANUAL = '1'
        $settings.VICTORY_DUMP_TARGETS = '1'
        $settings.VICTORY_LOG += ',victory_gpu::capture=info'
        Write-Host "Segure F9 no jogo para capturar um quadro em $capture"
    }
    if ($MedirLuz) {
        $settings.VICTORY_LIGHT_PROBE = Join-Path $logDir "luz-$stamp.csv"
        Write-Host "Exposicao e iluminacao em $($settings.VICTORY_LIGHT_PROBE)"
    }
    if ($PastaCacheTexturas) {
        $settings.VICTORY_LOG += ',victory_gpu::texstore=info'
    }
    if ($RastrearArquivos) {
        $settings.VICTORY_DSTORAGE_LOG = Join-Path $logDir "arquivos-$stamp.tsv"
        Write-Host "Leituras por arquivo em $($settings.VICTORY_DSTORAGE_LOG)"
    }
    Write-Host "Diagnostico em $log"
    & $launcher @launch *> $log
} else {
    & $launcher @launch
}
exit $LASTEXITCODE
