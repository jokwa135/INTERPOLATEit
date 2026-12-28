param(
    [string]$Version
)

$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$CargoToml = Join-Path $Root 'src-tauri\Cargo.toml'
if (-not $Version) {
    $Version = (Select-String -Path $CargoToml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
}

$Exe = Join-Path $Root 'src-tauri\target\release\interpolateit.exe'
if (-not (Test-Path $Exe)) {
    throw "Build release first: cargo build --release --manifest-path src-tauri/Cargo.toml"
}

$Dist = Join-Path $Root 'dist'
$Stage = Join-Path $Dist "INTERPOLATEit-$Version-win-x64"
if (Test-Path $Stage) { Remove-Item -Recurse -Force $Stage }
New-Item -ItemType Directory -Force -Path $Stage | Out-Null

Copy-Item -Force $Exe (Join-Path $Stage 'interpolateit.exe')
Copy-Item -Force (Join-Path $Root 'README.md') (Join-Path $Stage 'README.md')
Copy-Item -Force (Join-Path $Root 'LICENSE') (Join-Path $Stage 'LICENSE')
if (Test-Path (Join-Path $Root 'THIRD_PARTY_NOTICES.md')) {
    Copy-Item -Force (Join-Path $Root 'THIRD_PARTY_NOTICES.md') (Join-Path $Stage 'THIRD_PARTY_NOTICES.md')
}

$ZipPath = Join-Path $Dist "interpolateit-$Version-win-x64.zip"
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path "$Stage\*" -DestinationPath $ZipPath -CompressionLevel Optimal

$Hash = (Get-FileHash -Algorithm SHA256 $ZipPath).Hash.ToLower()
$Size = (Get-Item $ZipPath).Length
$HashLines = @("$Hash  interpolateit-$Version-win-x64.zip")

$IsccPath = $null
$IsccCmd = Get-Command iscc -ErrorAction SilentlyContinue
if ($IsccCmd) {
    $IsccPath = $IsccCmd.Source
} else {
    $Candidates = @(
        'D:\AI\Tools\InnoSetup6\ISCC.exe',
        'C:\Program Files (x86)\Inno Setup 6\ISCC.exe',
        'C:\Program Files\Inno Setup 6\ISCC.exe'
    )
    foreach ($Cand in $Candidates) {
        if (Test-Path $Cand) {
            $IsccPath = $Cand
            break
        }
    }
}

$SetupExe = $null
if ($IsccPath) {
    & $IsccPath "-DMyAppVersion=$Version" (Join-Path $Root 'installer\windows\interpolateit.iss')
    if ($LASTEXITCODE -ne 0) {
        throw "ISCC failed with exit code $LASTEXITCODE"
    }
    $CandidateExe = Join-Path $Dist "INTERPOLATEit-Setup-$Version-x64.exe"
    if (Test-Path $CandidateExe) {
        $SetupExe = $CandidateExe
        $ExeHash = (Get-FileHash -Algorithm SHA256 $SetupExe).Hash.ToLower()
        $HashLines += "$ExeHash  INTERPOLATEit-Setup-$Version-x64.exe"
    }
}

$HashLines | Set-Content -Encoding utf8 (Join-Path $Dist 'SHA256SUMS.txt')
Remove-Item -Recurse -Force $Stage

Write-Output "DIST_ZIP=$ZipPath SIZE=$Size SHA256=$Hash"
if ($SetupExe) {
    $ExeSize = (Get-Item $SetupExe).Length
    Write-Output "DIST_EXE=$SetupExe SIZE=$ExeSize"
}
