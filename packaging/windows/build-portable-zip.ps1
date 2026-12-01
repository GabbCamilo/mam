param(
    [switch]$SkipBuild,
    [string]$OutputDir = "",
    [string]$PythonRuntimeDir = ""
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..\..")).Path
$BackendDir = Join-Path $RepoRoot "backend"
$FrontendDir = Join-Path $BackendDir "frontend"
$AiEngineDir = Join-Path $RepoRoot "ai-engine"

if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $RepoRoot "dist"
}

$StageDir = Join-Path $OutputDir "MAM-windows-x86_64"
$ZipStageDir = Join-Path $OutputDir "_STAGE_PORTABLE_TMP"
$ZipPath = Join-Path $OutputDir "MAM-windows-x86_64.zip"
$UpdateStageDir = Join-Path $OutputDir "MAM-windows-x86_64-update"
$UpdateZipPath = Join-Path $OutputDir "MAM-windows-x86_64-update.zip"
$ConnectorsDir = Join-Path $RepoRoot "connectors"
$ExtensionDir = Join-Path $RepoRoot "extension"

if (-not $SkipBuild) {
    Write-Host "==> Compilando frontend React + TypeScript..."
    Push-Location -LiteralPath $FrontendDir
    try {
        npm run build
        if ($LASTEXITCODE -ne 0) { throw "Falha ao compilar frontend." }
    } finally {
        Pop-Location
    }

    Write-Host "==> Compilando backend Rust (release)..."
    Push-Location -LiteralPath $BackendDir
    try {
        cargo build --release -p app
        if ($LASTEXITCODE -ne 0) { throw "Falha ao compilar backend release." }
    } finally {
        Pop-Location
    }
}

$ExePath = Join-Path $BackendDir "target\release\app.exe"
if (-not (Test-Path -LiteralPath $ExePath)) {
    throw "Executável não encontrado em: $ExePath"
}
$WebViewDll = Join-Path (Split-Path $ExePath -Parent) "WebView2Loader.dll"

function Copy-AppPayload {
    param([string]$TargetDir, [switch]$IncludeEmptyLibrary)

    New-Item -ItemType Directory -Path $TargetDir -Force | Out-Null

    foreach ($Sub in @("ai-engine", "connectors", "extension")) {
        $SubPath = Join-Path $TargetDir $Sub
        if (Test-Path -LiteralPath $SubPath) {
            Remove-Item -LiteralPath $SubPath -Recurse -Force
        }
        New-Item -ItemType Directory -Path $SubPath -Force | Out-Null
    }

    Copy-Item -LiteralPath $ExePath -Destination (Join-Path $TargetDir "app.exe") -Force
    if (Test-Path -LiteralPath $WebViewDll) {
        Copy-Item -LiteralPath $WebViewDll -Destination (Join-Path $TargetDir "WebView2Loader.dll") -Force
    } else {
        Write-Warning "WebView2Loader.dll não encontrado em $(Split-Path $ExePath -Parent)."
    }

    Copy-Item -LiteralPath (Join-Path $AiEngineDir "mam_ai_engine") -Destination (Join-Path $TargetDir "ai-engine\mam_ai_engine") -Recurse -Force
    Copy-Item -LiteralPath (Join-Path $AiEngineDir "requirements.txt") -Destination (Join-Path $TargetDir "ai-engine\requirements.txt") -Force

    if (Test-Path -LiteralPath $ConnectorsDir) {
        Get-ChildItem -LiteralPath $ConnectorsDir -Force | ForEach-Object {
            Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $TargetDir "connectors") -Recurse -Force
        }
    }
    if (Test-Path -LiteralPath $ExtensionDir) {
        Get-ChildItem -LiteralPath $ExtensionDir -Force | ForEach-Object {
            Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $TargetDir "extension") -Recurse -Force
        }
    }

    if (-not [string]::IsNullOrWhiteSpace($PythonRuntimeDir) -and (Test-Path -LiteralPath $PythonRuntimeDir)) {
        Write-Host "==> Incluindo runtime Python portátil de $PythonRuntimeDir..."
        $PyDest = Join-Path $TargetDir "python"
        if (Test-Path -LiteralPath $PyDest) { Remove-Item -LiteralPath $PyDest -Recurse -Force }
        Copy-Item -LiteralPath $PythonRuntimeDir -Destination $PyDest -Recurse -Force
    }

    if ($IncludeEmptyLibrary) {
        New-Item -ItemType Directory -Path (Join-Path $TargetDir "models") -Force | Out-Null
        New-Item -ItemType Directory -Path (Join-Path $TargetDir "MAM_LIBRARY\Manga") -Force | Out-Null
        New-Item -ItemType Directory -Path (Join-Path $TargetDir "MAM_LIBRARY\System") -Force | Out-Null
    }
}

Write-Host "==> Atualizando pasta portátil em $StageDir (sem mover MAM_LIBRARY)..."
foreach ($LockTarget in @((Join-Path $StageDir "app.exe"), (Join-Path $StageDir "WebView2Loader.dll"))) {
    if (Test-Path -LiteralPath $LockTarget) {
        try {
            $fs = [System.IO.File]::Open($LockTarget, [System.IO.FileMode]::Open, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None)
            $fs.Close()
        } catch {
            throw "O arquivo '$LockTarget' está em uso. Feche o Manga Archive Manager (app.exe) antes de atualizar."
        }
    }
}
Copy-AppPayload -TargetDir $StageDir -IncludeEmptyLibrary

Write-Host "==> Gerando $ZipPath em staging isolado..."
if (Test-Path -LiteralPath $ZipStageDir) { Remove-Item -LiteralPath $ZipStageDir -Recurse -Force }
Copy-AppPayload -TargetDir $ZipStageDir -IncludeEmptyLibrary
if (Test-Path -LiteralPath $ZipPath) { Remove-Item -LiteralPath $ZipPath -Force }
Compress-Archive -Path (Join-Path $ZipStageDir "*") -DestinationPath $ZipPath -CompressionLevel Optimal
Remove-Item -LiteralPath $ZipStageDir -Recurse -Force

Write-Host "==> Montando pacote de atualização incremental (sem MAM_LIBRARY)..."
if (Test-Path -LiteralPath $UpdateStageDir) { Remove-Item -LiteralPath $UpdateStageDir -Recurse -Force }
Copy-AppPayload -TargetDir $UpdateStageDir
if (Test-Path -LiteralPath $UpdateZipPath) { Remove-Item -LiteralPath $UpdateZipPath -Force }
Compress-Archive -Path (Join-Path $UpdateStageDir "*") -DestinationPath $UpdateZipPath -CompressionLevel Optimal
Remove-Item -LiteralPath $UpdateStageDir -Recurse -Force

Write-Host "==> Pacote portátil Windows gerado com sucesso: $ZipPath"
Write-Host "==> Pacote de atualização seguro (sem MAM_LIBRARY): $UpdateZipPath"
