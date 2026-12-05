param()
$ErrorActionPreference = 'Stop'
$taskboardRoot = Split-Path -Parent $PSScriptRoot
$taskboardCargoCommand = Get-Command cargo -ErrorAction SilentlyContinue
$taskboardCargo = if ($taskboardCargoCommand) { $taskboardCargoCommand.Source } else { Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
$taskboardOriginalFlags = $env:CARGO_ENCODED_RUSTFLAGS
$taskboardFlags = @()
if ($taskboardOriginalFlags) { $taskboardFlags += $taskboardOriginalFlags.Split([char]31) }
elseif ($env:RUSTFLAGS) { $taskboardFlags += $env:RUSTFLAGS.Split(' ', [StringSplitOptions]::RemoveEmptyEntries) }
$taskboardFlags += @('-C', 'target-feature=+crt-static', "--remap-path-prefix=$env:USERPROFILE=home", "--remap-path-prefix=$taskboardRoot=taskboard")
$env:CARGO_ENCODED_RUSTFLAGS = $taskboardFlags -join [char]31
Push-Location -LiteralPath $taskboardRoot
try {
    # Apply to dependencies too: panic locations must not expose local build paths.
    & $taskboardCargo build --release --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'A compilação falhou.' }
    New-Item -ItemType Directory -Force -Path (Join-Path $taskboardRoot 'dist') | Out-Null
    Copy-Item -LiteralPath (Join-Path $taskboardRoot 'target\x86_64-pc-windows-msvc\release\taskboard.exe') -Destination (Join-Path $taskboardRoot 'dist\Taskboard.exe')
    Copy-Item -LiteralPath (Join-Path $taskboardRoot 'README.md') -Destination (Join-Path $taskboardRoot 'dist\LEIA-ME.md')
    Copy-Item -LiteralPath (Join-Path $taskboardRoot 'LICENSE') -Destination (Join-Path $taskboardRoot 'dist\LICENSE')
    Copy-Item -LiteralPath (Join-Path $taskboardRoot 'THIRD_PARTY_NOTICES.md') -Destination (Join-Path $taskboardRoot 'dist\THIRD_PARTY_NOTICES.md')
    Write-Output (Join-Path $taskboardRoot 'dist\Taskboard.exe')
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $taskboardOriginalFlags
    Pop-Location
}
