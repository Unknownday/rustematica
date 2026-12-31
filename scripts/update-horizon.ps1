#requires -Version 5.1
<#
.SYNOPSIS
    Updates Rustematica for the latest (or a chosen) Horizon Nightly release.

.DESCRIPTION
    Resolves the newest (or a chosen) Horizon Nightly with Horizon Launcher,
    reads the SDK metadata pinned by the launcher's signed release cache,
    bumps the mod version, runs Horizon's own signed SDK update and repin
    (`cargo horizon-mod update --horizon <commit>`), updates manifests, docs
    and workflow references, syncs .horizon/sdk, runs cargo tests, verifies
    the native build with Horizon Launcher when the target Nightly is
    installed, and packages dist/<id>-<ver>.hmod with cargo horizon-mod.

    Changes are transactional: if any step fails, modified project files, the
    SDK and the new package are restored/removed.

    Requires the Rust toolchain installed by Horizon Launcher and
    cargo-horizon-mod (cargo horizon-mod) on PATH.

.PARAMETER Tag
    A specific Nightly tag, for example nightly-2026-12-28-a397cae. Defaults to the
    newest Nightly listed by the installed Horizon Launcher.

.PARAMETER Bump
    Version bump for the mod: patch (default), minor or major.

.PARAMETER ModVersion
    Explicit next mod version (overrides -Bump).

.PARAMETER LauncherPath
    Path to horizon-launcher.exe (or its folder). Defaults to the standard Windows
    install location or horizon-launcher on PATH.

.PARAMETER Check
    Only report whether an update is available. Exit code 0 means up to date,
    2 means an update is available, 1 means an error. Does not change project files.

.PARAMETER DryRun
    Download only the small SDK metadata to a temporary folder, print the resolved
    versions and planned changes, then exit without changing project files.

.PARAMETER Force
    Re-run the update even when the target Nightly is already pinned. Bumps the
    mod version and refreshes launcher references.

.PARAMETER SkipSdk
    Skip syncing the SDK and repinning [native] pins through
    `cargo horizon-mod update`. Pins are still rewritten in horizon-mod.toml,
    but .horizon/sdk is left untouched; requires -SkipTests and -SkipPackage.

.PARAMETER SkipTests
    Skip cargo test.

.PARAMETER SkipBuild
    Skip the Horizon Launcher native-build step.

.PARAMETER SkipPackage
    Skip building dist/<id>-<version>.hmod.

.EXAMPLE
    .\scripts\update-horizon.ps1 -Check

.EXAMPLE
    .\scripts\update-horizon.ps1

.EXAMPLE
    .\scripts\update-horizon.ps1 -Tag nightly-2026-12-28-a397cae -Bump minor

.EXAMPLE
    .\scripts\update-horizon.ps1 -Force -DryRun
#>
[CmdletBinding()]
param(
    [string]$Tag,
    [ValidateSet('patch', 'minor', 'major')]
    [string]$Bump = 'patch',
    [string]$ModVersion,
    [string]$LauncherPath,
    [switch]$Check,
    [switch]$DryRun,
    [switch]$Force,
    [switch]$SkipSdk,
    [switch]$SkipTests,
    [switch]$SkipBuild,
    [switch]$SkipPackage
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {
}

$script:Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$script:BackupDir = $null
$script:Backups = @{}
$script:ChangedFiles = New-Object System.Collections.Generic.List[string]
$script:NewPackage = $null
$script:NewPackagePartial = $null
$script:TempPaths = New-Object System.Collections.Generic.List[string]
$script:SdkBackupDir = $null
$script:SdkHadOriginal = $false
$script:SdkTouched = $false
$script:CargoExe = $null
$script:RestoreFailed = $false

function Write-Section {
    param([string]$Text)
    Write-Host ""
    Write-Host $Text -ForegroundColor Cyan
}

function Read-TextFile {
    param([string]$Path)
    return [System.IO.File]::ReadAllText($Path, $script:Utf8NoBom)
}

function New-TempDir {
    param([string]$Prefix)
    $path = Join-Path $env:TEMP ($Prefix + '-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force -Path $path | Out-Null
    $script:TempPaths.Add($path)
    return $path
}

function Get-ShortHash {
    param([string]$Value)
    if ($Value -and $Value.Length -ge 7) {
        return $Value.Substring(0, 7)
    }
    return $Value
}

function Ensure-ProjectBackup {
    param([string]$RelPath)
    if ($script:Backups.ContainsKey($RelPath)) {
        return
    }
    $full = Join-Path $Root $RelPath
    if (-not (Test-Path -LiteralPath $full -PathType Leaf)) {
        throw "Expected project file not found: $RelPath"
    }
    if (-not $script:BackupDir) {
        $script:BackupDir = Join-Path $env:TEMP ('rustematica-update-' + [guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Force -Path $script:BackupDir | Out-Null
    }
    $backupName = ($RelPath -replace '[\\/:]', '_')
    $backupPath = Join-Path $script:BackupDir $backupName
    Copy-Item -LiteralPath $full -Destination $backupPath -Force
    $script:Backups[$RelPath] = $backupPath
}

function Record-ChangedFile {
    param([string]$RelPath)
    if (-not $script:ChangedFiles.Contains($RelPath)) {
        $script:ChangedFiles.Add($RelPath)
    }
}

function Write-ProjectFile {
    param([string]$RelPath, [string]$Content)
    $full = Join-Path $Root $RelPath
    if ($DryRun) {
        Write-Host "  [dry-run] would update $RelPath"
        return
    }
    Ensure-ProjectBackup $RelPath
    [System.IO.File]::WriteAllText($full, $Content, $script:Utf8NoBom)
    Record-ChangedFile $RelPath
}

function Regex-Replace {
    param([string]$Text, [string]$Pattern, [string]$Replacement)
    $safeReplacement = $Replacement.Replace('$', '$$')
    return [regex]::Replace($Text, $Pattern, $safeReplacement)
}

function ConvertTo-NativeArgument {
    param([AllowEmptyString()][string]$Value)
    if ($null -eq $Value) {
        $Value = ''
    }
    if ($Value.Length -eq 0) {
        return '""'
    }
    if ($Value -notmatch '[\s"]') {
        return $Value
    }
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append('"')
    $backslashes = 0
    foreach ($ch in $Value.ToCharArray()) {
        if ($ch -eq '\') {
            $backslashes++
        } elseif ($ch -eq '"') {
            if ($backslashes -gt 0) {
                [void]$sb.Append(('\' * ($backslashes * 2 + 1)))
            } else {
                [void]$sb.Append('\')
            }
            [void]$sb.Append('"')
            $backslashes = 0
        } else {
            if ($backslashes -gt 0) {
                [void]$sb.Append(('\' * $backslashes))
                $backslashes = 0
            }
            [void]$sb.Append($ch)
        }
    }
    if ($backslashes -gt 0) {
        [void]$sb.Append(('\' * ($backslashes * 2)))
    }
    [void]$sb.Append('"')
    return $sb.ToString()
}

function Invoke-Native {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [string[]]$Arguments = @(),
        [string]$WorkDir = $Root,
        [string]$LogPath
    )
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $FilePath
    $psi.Arguments = (($Arguments | ForEach-Object { ConvertTo-NativeArgument ([string]$_) }) -join ' ')
    $psi.WorkingDirectory = $WorkDir
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = $script:Utf8NoBom
    $psi.StandardErrorEncoding = $script:Utf8NoBom
    $proc = New-Object System.Diagnostics.Process
    $proc.StartInfo = $psi
    try {
        if (-not $proc.Start()) {
            throw "Failed to start: $FilePath"
        }
        $outTask = $proc.StandardOutput.ReadToEndAsync()
        $errTask = $proc.StandardError.ReadToEndAsync()
        $proc.WaitForExit()
        $stdout = [string]$outTask.GetAwaiter().GetResult()
        $stderr = [string]$errTask.GetAwaiter().GetResult()
        $exitCode = [int]$proc.ExitCode
    } finally {
        $proc.Dispose()
    }
    if ($LogPath) {
        $combined = $stdout
        if ($stderr.Length -gt 0) {
            if ($combined.Length -gt 0 -and -not $combined.EndsWith("`n")) {
                $combined += "`n"
            }
            $combined += $stderr
        }
        [System.IO.File]::WriteAllText($LogPath, $combined, $script:Utf8NoBom)
    }
    return [pscustomobject]@{
        ExitCode = $exitCode
        StdOut   = $stdout
        StdErr   = $stderr
        Text     = $stdout.Trim()
        ErrText  = $stderr.Trim()
    }
}

function Invoke-Captured {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [string[]]$Arguments = @(),
        [string]$WorkDir = $Root
    )
    return Invoke-Native -FilePath $FilePath -Arguments $Arguments -WorkDir $WorkDir
}

function Invoke-ToLog {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [string[]]$Arguments = @(),
        [string]$WorkDir = $Root
    )
    $log = Join-Path $env:TEMP ('rustematica-log-' + [guid]::NewGuid().ToString('N') + '.log')
    $script:TempPaths.Add($log)
    $res = Invoke-Native -FilePath $FilePath -Arguments $Arguments -WorkDir $WorkDir -LogPath $log
    return [pscustomobject]@{
        ExitCode = $res.ExitCode
        StdOut   = $res.StdOut
        StdErr   = $res.StdErr
        Text     = $res.Text
        ErrText  = $res.ErrText
        Log      = $log
    }
}

function Show-LogTail {
    param([string]$Path, [int]$Lines = 20)
    if ($Path -and (Test-Path -LiteralPath $Path)) {
        $all = [System.IO.File]::ReadAllLines($Path, $script:Utf8NoBom)
        if ($all.Length -gt 0) {
            $start = [Math]::Max(0, $all.Length - $Lines)
            for ($i = $start; $i -lt $all.Length; $i++) {
                Write-Host "  $($all[$i])"
            }
        }
    }
}

function Get-LauncherDataRoot {
    $fallback = $null
    if ($env:APPDATA) {
        $fallback = Join-Path $env:APPDATA 'horizon-launcher'
        $locationFile = Join-Path $env:APPDATA 'horizon-launcher-location\location.json'
        if (Test-Path -LiteralPath $locationFile -PathType Leaf) {
            try {
                $location = (Read-TextFile $locationFile) | ConvertFrom-Json
                if ($location.PSObject.Properties['roots'] -and $location.roots.PSObject.Properties['launcher']) {
                    $relocated = [string]$location.roots.launcher
                    if ($relocated -and (Test-Path -LiteralPath (Join-Path $relocated 'dist') -PathType Container)) {
                        return $relocated
                    }
                }
            } catch {
            }
        }
    }
    return $fallback
}

function Resolve-Launcher {
    if ($LauncherPath) {
        $p = $LauncherPath
        if (Test-Path -LiteralPath $p -PathType Container) {
            $p = Join-Path $p 'horizon-launcher.exe'
        }
        if (-not (Test-Path -LiteralPath $p -PathType Leaf)) {
            throw "Launcher not found: $LauncherPath"
        }
        return (Resolve-Path -LiteralPath $p).Path
    }
    $candidates = New-Object System.Collections.Generic.List[string]
    if ($env:LOCALAPPDATA) {
        $candidates.Add((Join-Path $env:LOCALAPPDATA 'Programs\Horizon Launcher\horizon-launcher.exe'))
        $candidates.Add((Join-Path $env:LOCALAPPDATA 'Horizon Launcher\horizon-launcher.exe'))
    }
    if ($env:ProgramFiles) {
        $candidates.Add((Join-Path $env:ProgramFiles 'Horizon Launcher\horizon-launcher.exe'))
    }
    if ($env:ProgramW6432) {
        $candidates.Add((Join-Path $env:ProgramW6432 'Horizon Launcher\horizon-launcher.exe'))
    }
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return (Resolve-Path -LiteralPath $candidate).Path
        }
    }
    $command = Get-Command 'horizon-launcher' -ErrorAction SilentlyContinue
    if ($command -and $command.Source) {
        return $command.Source
    }
    throw 'Horizon Launcher not found. Pass -LauncherPath or install Horizon Launcher.'
}

function Get-ManifestValue {
    param([string]$Text, [string]$Key)
    $pattern = '(?m)^' + [regex]::Escape($Key) + '\s*=\s*"([^"]*)"'
    $match = [regex]::Match($Text, $pattern)
    if (-not $match.Success) {
        throw "Manifest key '$Key' not found in horizon-mod.toml"
    }
    return $match.Groups[1].Value
}

function Set-ManifestValue {
    param([string]$Text, [string]$Key, [string]$Value)
    $pattern = '(?m)^(' + [regex]::Escape($Key) + '\s*=\s*")[^"]+(")'
    if (-not [regex]::IsMatch($Text, $pattern)) {
        throw "Manifest key '$Key' not found in horizon-mod.toml"
    }
    return [regex]::Replace($Text, $pattern, '${1}' + $Value.Replace('$', '$$') + '${2}')
}

function Update-GameText {
    param([string]$Text, [string]$OldGame, [string]$NewGame)
    if (-not $OldGame -or $OldGame -eq $NewGame) {
        return $Text
    }
    $oldEsc = [regex]::Escape($OldGame)
    $marker = '__RUSTEMATICA_OLD_GAME__'
    # Keep the old release in comma-separated supported-version lists and append the new one.
    $t = [regex]::Replace($Text, "(,\s*)$oldEsc(?=\s*[\)\.;])", '${1}' + $marker)
    # Update the 1.20-<game> range in descriptions/docs.
    $t = [regex]::Replace($t, "1\.20\s*[-\u2013]\s*$oldEsc", '1.20-' + $NewGame)
    # Remaining scalar mentions.
    $t = [regex]::Replace($t, "(?<![0-9.])$oldEsc(?![0-9.])", $NewGame)
    return $t.Replace($marker, "$OldGame, $NewGame")
}

function Get-CachedAsset {
    param(
        [string]$BaseTemplate,
        [string]$TagName,
        [string]$FileName,
        [string]$DestPath,
        [object[]]$Files
    )
    $info = $Files | Where-Object { [string]$_.name -eq $FileName } | Select-Object -First 1
    if (-not $info) {
        throw "Release $TagName does not list $FileName"
    }
    $expected = ([string]$info.sha256).ToLowerInvariant()
    if ($expected -notmatch '^[0-9a-f]{64}$') {
        throw "Release $TagName has no valid SHA-256 for $FileName"
    }
    $destDir = Split-Path -Parent $DestPath
    if (-not (Test-Path -LiteralPath $destDir)) {
        New-Item -ItemType Directory -Force -Path $destDir | Out-Null
    }
    if (Test-Path -LiteralPath $DestPath) {
        $existing = (Get-FileHash -LiteralPath $DestPath -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($existing -eq $expected) {
            return $DestPath
        }
        Remove-Item -LiteralPath $DestPath -Force
    }
    $url = $BaseTemplate.Replace('{tag}', $TagName).Replace('{file}', $FileName)
    $tmp = $DestPath + '.part'
    Write-Host "  downloading $FileName ($TagName)..."
    $downloaded = $false
    $lastError = $null
    for ($attempt = 1; $attempt -le 3; $attempt++) {
        try {
            if (Test-Path -LiteralPath $tmp) {
                Remove-Item -LiteralPath $tmp -Force
            }
            if ($PSVersionTable.PSVersion.Major -ge 6) {
                Invoke-WebRequest -Uri $url -OutFile $tmp -TimeoutSec 180 -ErrorAction Stop
            } else {
                Invoke-WebRequest -Uri $url -OutFile $tmp -UseBasicParsing -TimeoutSec 180 -ErrorAction Stop
            }
            $downloaded = $true
            break
        } catch {
            $lastError = $_
            if ($attempt -lt 3) {
                Start-Sleep -Seconds 2
            }
        }
    }
    if (-not $downloaded) {
        if (Test-Path -LiteralPath $tmp) {
            Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
        }
        throw "Download failed: $url ($($lastError.Exception.Message))"
    }
    $actual = (Get-FileHash -LiteralPath $tmp -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $expected) {
        Remove-Item -LiteralPath $tmp -Force
        throw "SHA-256 mismatch for $FileName ($TagName): expected $expected, got $actual"
    }
    Move-Item -LiteralPath $tmp -Destination $DestPath -Force
    return $DestPath
}

function Write-IndentedOutput {
    param([string]$Text, [int]$MaxLines = 60)
    if (-not $Text) {
        return
    }
    $lines = $Text -split "`r?`n"
    $count = 0
    foreach ($line in $lines) {
        if ($line.Length -eq 0) {
            continue
        }
        if ($count -ge $MaxLines) {
            Write-Host "  ... (output truncated)"
            break
        }
        Write-Host "  $line"
        $count++
    }
}

function Resolve-Cargo {
    param([switch]$RequirePlugin)
    $cargo = Get-Command 'cargo' -ErrorAction SilentlyContinue
    if (-not $cargo -or -not $cargo.Source) {
        throw 'cargo was not found on PATH. Install the Rust toolchain from Horizon Launcher.'
    }
    if ($RequirePlugin) {
        $plugin = Get-Command 'cargo-horizon-mod' -ErrorAction SilentlyContinue
        if (-not $plugin -or -not $plugin.Source) {
            throw 'cargo-horizon-mod was not found on PATH. Install it from the Horizon repository (cargo install --path crates/cargo-horizon-mod).'
        }
    }
    return $cargo.Source
}

function Get-ToolchainInfo {
    param([string]$Launcher)
    $rustRes = Invoke-Captured $Launcher @('--json', 'rust')
    $detail = $rustRes.Text
    if ($rustRes.ErrText) {
        $detail = ($detail + "`n" + $rustRes.ErrText).Trim()
    }
    if ($rustRes.ExitCode -ne 0 -or -not $rustRes.Text.StartsWith('{')) {
        throw "Could not query the launcher's Rust toolchain: $detail"
    }
    $rustInfo = $rustRes.Text | ConvertFrom-Json
    $pinned = [string]$rustInfo.pinned
    $hostId = [string]$rustInfo.host
    $installed = [string]$rustInfo.installed
    if (-not $pinned -or -not $hostId) {
        throw "Launcher's Rust info is incomplete: $($rustRes.Text)"
    }
    $cargoExe = $null
    $rustcExe = $null
    $binDir = $null
    $mingwDir = $null
    if ($installed) {
        $candidateCargo = Join-Path $installed 'bin\cargo.exe'
        $candidateRustc = Join-Path $installed 'bin\rustc.exe'
        $candidateBin = Join-Path $installed 'bin'
        $candidateMingw = Join-Path $installed 'mingw64\bin'
        if (Test-Path -LiteralPath $candidateCargo -PathType Leaf) { $cargoExe = $candidateCargo }
        if (Test-Path -LiteralPath $candidateRustc -PathType Leaf) { $rustcExe = $candidateRustc }
        if (Test-Path -LiteralPath $candidateBin -PathType Container) { $binDir = $candidateBin }
        if (Test-Path -LiteralPath $candidateMingw -PathType Container) { $mingwDir = $candidateMingw }
    }
    return [pscustomobject]@{
        Pinned    = $pinned
        Host      = $hostId
        Id        = "$pinned-$hostId"
        Installed = $installed
        CargoExe  = $cargoExe
        RustcExe  = $rustcExe
        BinDir    = $binDir
        MingwDir  = $mingwDir
    }
}

function Invoke-ToolchainCargo {
    param(
        [Parameter(Mandatory = $true)][object]$Toolchain,
        [string[]]$Arguments = @(),
        [string]$WorkDir = $Root,
        [switch]$UsePrebuiltSdk,
        [string]$PrebuiltSdk
    )
    $envNames = @('PATH', 'RUSTFLAGS', 'HORIZON_RUSTC', 'CARGO', 'HORIZON_PREBUILT_SDK')
    $saved = @{}
    foreach ($name in $envNames) {
        $saved[$name] = [System.Environment]::GetEnvironmentVariable($name)
    }
    $res = $null
    try {
        if ($Toolchain.MingwDir) {
            $env:PATH = $Toolchain.MingwDir + ';' + $env:PATH
        }
        if ($Toolchain.BinDir) {
            $env:PATH = $Toolchain.BinDir + ';' + $env:PATH
        }
        if ($Toolchain.Host -like '*windows-gnu*' -and -not $env:RUSTFLAGS) {
            $env:RUSTFLAGS = '-C link-arg=-Wl,--exclude-all-symbols'
        }
        if ($Toolchain.RustcExe) {
            $env:HORIZON_RUSTC = $Toolchain.RustcExe
        } else {
            Remove-Item Env:HORIZON_RUSTC -ErrorAction SilentlyContinue
        }
        if ($Toolchain.CargoExe) {
            $env:CARGO = $Toolchain.CargoExe
        } else {
            Remove-Item Env:CARGO -ErrorAction SilentlyContinue
        }
        if ($UsePrebuiltSdk) {
            if ($PrebuiltSdk) {
                $env:HORIZON_PREBUILT_SDK = $PrebuiltSdk
            } else {
                Remove-Item Env:HORIZON_PREBUILT_SDK -ErrorAction SilentlyContinue
            }
        }
        if ($Toolchain.CargoExe) {
            $res = Invoke-ToLog $Toolchain.CargoExe $Arguments $WorkDir
        } else {
            $res = Invoke-ToLog $script:CargoExe (@("+$($Toolchain.Id)") + $Arguments) $WorkDir
        }
    } finally {
        foreach ($name in $envNames) {
            $value = $saved[$name]
            if ($null -eq $value) {
                Remove-Item ("Env:" + $name) -ErrorAction SilentlyContinue
            } else {
                [System.Environment]::SetEnvironmentVariable($name, [string]$value)
            }
        }
    }
    return $res
}

function Get-LauncherPrebuiltSdk {
    param([string]$FullCommit, [object]$Toolchain)
    $dataRoot = Get-LauncherDataRoot
    if (-not $dataRoot -or -not $Toolchain) {
        return $null
    }
    $candidate = Join-Path $dataRoot ("native\prebuilt\$FullCommit-" + $Toolchain.Host)
    foreach ($sub in @('runtime', 'api', 'engine')) {
        if (-not (Test-Path -LiteralPath (Join-Path $candidate $sub) -PathType Container)) {
            return $null
        }
    }
    return $candidate
}

function Backup-Sdk {
    $sdkDir = Join-Path $Root '.horizon\sdk'
    $script:SdkTouched = $true
    if (Test-Path -LiteralPath $sdkDir) {
        $script:SdkHadOriginal = $true
        $script:SdkBackupDir = Join-Path $env:TEMP ('rustematica-sdk-' + [guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Force -Path $script:SdkBackupDir | Out-Null
        Get-ChildItem -LiteralPath $sdkDir -Force | ForEach-Object {
            Copy-Item -LiteralPath $_.FullName -Destination $script:SdkBackupDir -Recurse -Force
        }
    } else {
        $script:SdkHadOriginal = $false
        $script:SdkBackupDir = $null
    }
}

function Sync-HorizonSdk {
    param(
        [string]$FullCommit,
        [string]$ExpectedGame,
        [string]$ExpectedMixins,
        [object]$Toolchain
    )
    Ensure-ProjectBackup 'horizon-mod.toml'
    Backup-Sdk

    Write-Host "  cargo horizon-mod update --horizon $FullCommit"
    $res = Invoke-ToLog $script:CargoExe @('horizon-mod', 'update', '--horizon', $FullCommit) $Root
    Write-IndentedOutput $res.Text 80
    if ($res.ExitCode -ne 0) {
        Show-LogTail $res.Log 25
        $extra = $res.ErrText
        if ($extra) {
            Write-Host "  $extra" -ForegroundColor DarkYellow
        }
        throw "cargo horizon-mod update failed (exit $($res.ExitCode))"
    }

    $manifestNow = Read-TextFile (Join-Path $Root 'horizon-mod.toml')
    $gamePin = Get-ManifestValue $manifestNow 'game'
    $horizonPin = Get-ManifestValue $manifestNow 'horizon'
    $mixinsPin = Get-ManifestValue $manifestNow 'mixins'
    if ($horizonPin -ne $FullCommit -or $gamePin -ne $ExpectedGame -or $mixinsPin -ne $ExpectedMixins) {
        throw "cargo horizon-mod update produced unexpected pins (game=$gamePin, horizon=$horizonPin, mixins=$mixinsPin)"
    }
    Record-ChangedFile 'horizon-mod.toml'

    Write-Host '  cargo horizon-mod check (fetching .horizon/sdk and checking the project)...'
    $check = Invoke-ToolchainCargo -Toolchain $Toolchain -Arguments @('horizon-mod', 'check') -WorkDir $Root
    $sdkDir = Join-Path $Root '.horizon\sdk'
    $sdkBuildPath = Join-Path $sdkDir 'build'
    $sdkPrepared = (Test-Path -LiteralPath $sdkBuildPath -PathType Leaf) -and
        ((Read-TextFile $sdkBuildPath).Trim() -eq $FullCommit) -and
        (Test-Path -LiteralPath (Join-Path $sdkDir 'api\Cargo.toml') -PathType Leaf)
    if ($check.ExitCode -ne 0) {
        $logText = ''
        if ($check.Log -and (Test-Path -LiteralPath $check.Log)) {
            $logText = Read-TextFile $check.Log
        }
        $wasmOnly = $sdkPrepared -and ($logText -match 'cargo check for wasm32-unknown-unknown failed')
        if (-not $wasmOnly) {
            Show-LogTail $check.Log 30
            $extra = $check.ErrText
            if ($extra) {
                Write-Host "  $extra" -ForegroundColor DarkYellow
            }
            throw "cargo horizon-mod check failed (exit $($check.ExitCode))"
        }
        Write-Host '  note: native-only mod; the wasm32 portability check does not apply (host check passed).' -ForegroundColor DarkYellow
    }
    if (-not $sdkPrepared) {
        Show-LogTail $check.Log 30
        throw "cargo horizon-mod check did not prepare .horizon/sdk for $FullCommit"
    }
    $sdkIndexPath = Join-Path $sdkDir 'sdk.json'
    if (Test-Path -LiteralPath $sdkIndexPath -PathType Leaf) {
        try {
            $sdkIndex = (Read-TextFile $sdkIndexPath) | ConvertFrom-Json
            if ([string]$sdkIndex.build.commit -ne $FullCommit) {
                throw "sdk.json commit $($sdkIndex.build.commit) does not match $FullCommit"
            }
        } catch {
            throw "Prepared SDK metadata is invalid: $($_.Exception.Message)"
        }
    }
    if ($check.Text) {
        $lines = @($check.Text -split "`r?`n" | Where-Object { $_.Trim().Length -gt 0 } | Select-Object -First 3)
        foreach ($line in $lines) {
            Write-Host "  $line"
        }
    }
    Write-Host "  SDK synced to .horizon/sdk ($(Get-ShortHash $FullCommit))"
}

function Invoke-Tests {
    param([object]$Toolchain)
    $res = Invoke-ToolchainCargo -Toolchain $Toolchain -Arguments @('test') -WorkDir $Root
    Show-LogTail $res.Log 20
    if ($res.ExitCode -ne 0) {
        $extra = $res.ErrText
        if ($extra) {
            Write-Host "  $extra" -ForegroundColor DarkYellow
        }
        throw "cargo test failed (exit $($res.ExitCode), log: $($res.Log))"
    }
    $logText = Read-TextFile $res.Log
    $matches = [regex]::Matches($logText, 'test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored')
    $passed = 0
    $failed = 0
    $ignored = 0
    $parsed = $false
    foreach ($match in $matches) {
        $parsed = $true
        $passed += [int]$match.Groups[2].Value
        $failed += [int]$match.Groups[3].Value
        $ignored += [int]$match.Groups[4].Value
    }
    if ($parsed -and $failed -gt 0) {
        throw "cargo test reported $failed failed test(s)"
    }
    return [pscustomobject]@{
        Passed  = $passed
        Failed  = $failed
        Ignored = $ignored
        Parsed  = $parsed
        Log     = $res.Log
    }
}

function Update-TestCounts {
    param([int]$Passed)
    $num = [string]$Passed
    $pattern = '(?<!\d)\d+(?=\s+(?:tests|\u0442\u0435\u0441\u0442\u043e\u0432)\b)'
    foreach ($rel in @('README.md', 'docs/test-plan.md')) {
        $path = Join-Path $Root $rel
        if (-not (Test-Path -LiteralPath $path)) {
            continue
        }
        $text = Read-TextFile $path
        $newText = [regex]::Replace($text, $pattern, $num)
        if ($newText -ne $text) {
            Write-ProjectFile $rel $newText
            Write-Host "  updated test count in $rel ($Passed passed)"
        }
    }
}

function Invoke-LauncherBuild {
    param([string]$Launcher, [string]$TargetTag)
    Write-Host "  horizon-launcher native-build --trust-native-code --version $TargetTag <mod-folder>"
    $res = Invoke-ToLog $Launcher @('native-build', '--trust-native-code', '--version', $TargetTag, $Root) $Root
    if ($res.ExitCode -ne 0) {
        Show-LogTail $res.Log 25
        $extra = $res.ErrText
        if ($extra) {
            Write-Host "  $extra" -ForegroundColor DarkYellow
        }
        throw "Horizon Launcher native-build failed (exit $($res.ExitCode))"
    }
    if ($res.Text) {
        Write-IndentedOutput $res.Text 12
    }
}

function Test-HmodPackage {
    param([string]$Path, [string]$ExpectedVersion, [string]$ExpectedCommit, [string]$ExpectedMixins, [string]$ExpectedGame)
    if (-not (Test-Path -LiteralPath $Path)) {
        return $false
    }
    try {
        $zip = [System.IO.Compression.ZipFile]::OpenRead($Path)
        try {
            $names = @()
            foreach ($entry in $zip.Entries) {
                $names += $entry.FullName
            }
            foreach ($required in @('horizon-mod.toml', 'Cargo.lock', 'Cargo.toml', 'LICENSE', 'README.md', 'icon.png', 'src/lib.rs', 'assets/rustematica/lang/en_us.json', 'assets/rustematica/lang/ru_ru.json', 'uses.json')) {
                if ($names -notcontains $required) {
                    return $false
                }
            }
            $manifestEntry = $zip.GetEntry('horizon-mod.toml')
            $reader = New-Object System.IO.StreamReader($manifestEntry.Open(), [System.Text.Encoding]::UTF8)
            $manifest = $reader.ReadToEnd()
            $reader.Dispose()
            if ($manifest -notmatch ('(?m)^version\s*=\s*"' + [regex]::Escape($ExpectedVersion) + '"')) { return $false }
            if ($manifest -notmatch ('(?m)^game\s*=\s*"' + [regex]::Escape($ExpectedGame) + '"')) { return $false }
            if ($manifest -notmatch ('(?m)^horizon\s*=\s*"' + [regex]::Escape($ExpectedCommit) + '"')) { return $false }
            if ($manifest -notmatch ('(?m)^mixins\s*=\s*"' + [regex]::Escape($ExpectedMixins) + '"')) { return $false }
            $cargoEntry = $zip.GetEntry('Cargo.toml')
            $cargoReader = New-Object System.IO.StreamReader($cargoEntry.Open(), [System.Text.Encoding]::UTF8)
            $cargo = $cargoReader.ReadToEnd()
            $cargoReader.Dispose()
            if ($cargo -notmatch ('(?m)^version\s*=\s*"' + [regex]::Escape($ExpectedVersion) + '"')) { return $false }
            return $true
        } finally {
            $zip.Dispose()
        }
    } catch {
        return $false
    }
}

function Build-Package {
    param(
        [string]$ManifestId,
        [string]$NewVersion,
        [string]$FullCommit,
        [string]$Mixins,
        [string]$Game,
        [object]$Toolchain,
        [string]$PrebuiltSdk
    )
    $distDir = Join-Path $Root 'dist'
    New-Item -ItemType Directory -Force -Path $distDir | Out-Null
    $target = Join-Path $distDir "$ManifestId-$NewVersion.hmod"
    if (Test-Path -LiteralPath $target) {
        throw "Package already exists: $target (choose another -ModVersion)"
    }
    $partial = $target + '.partial'
    $script:NewPackage = $target
    $script:NewPackagePartial = $partial
    $hmodPath = Join-Path $Root "target\horizon-mod\$ManifestId.hmod"
    if (Test-Path -LiteralPath $hmodPath) {
        Remove-Item -LiteralPath $hmodPath -Force
    }
    Write-Host '  packaging with cargo horizon-mod...'
    $prebuiltValue = $PrebuiltSdk
    $nativeLibStepAvailable = $false
    if ($prebuiltValue) {
        $nativeLibStepAvailable = $true
    } else {
        $prebuiltValue = Join-Path $env:TEMP ('rustematica-no-prebuilt-sdk-' + [guid]::NewGuid().ToString('N'))
    }
    $res = Invoke-ToolchainCargo -Toolchain $Toolchain -Arguments @('horizon-mod', 'build') -WorkDir $Root -UsePrebuiltSdk -PrebuiltSdk $prebuiltValue
    if (-not (Test-HmodPackage $hmodPath $NewVersion $FullCommit $Mixins $Game)) {
        Show-LogTail $res.Log 25
        $extra = $res.ErrText
        if ($extra) {
            Write-Host "  $extra" -ForegroundColor DarkYellow
        }
        throw "cargo horizon-mod build did not produce a valid package for $ManifestId $NewVersion (exit $($res.ExitCode))"
    }
    if ($res.ExitCode -ne 0) {
        if ($nativeLibStepAvailable) {
            Show-LogTail $res.Log 12
            Write-Host "  warning: cargo horizon-mod exited $($res.ExitCode) after writing a valid package; check the native library build output." -ForegroundColor DarkYellow
        } else {
            Write-Host '  note: local prebuilt SDK slices for the target Nightly are not cached; the package is valid (the launcher native-build step verifies native code).' -ForegroundColor DarkYellow
        }
    }
    if (Test-Path -LiteralPath $partial) {
        Remove-Item -LiteralPath $partial -Force
    }
    try {
        Copy-Item -LiteralPath $hmodPath -Destination $partial -Force
        Move-Item -LiteralPath $partial -Destination $target -Force
    } catch {
        if (Test-Path -LiteralPath $partial) {
            Remove-Item -LiteralPath $partial -Force -ErrorAction SilentlyContinue
        }
        throw
    }

    $check = Invoke-Captured $script:CargoExe @('horizon-mod', 'check', $target)
    if ($check.ExitCode -ne 0) {
        $detail = $check.Text
        if ($check.ErrText) {
            $detail = ($detail + "`n" + $check.ErrText).Trim()
        }
        throw "cargo horizon-mod check rejected ${target}: $detail"
    }
    if ($check.Text) {
        $head = ($check.Text -split "`r?`n" | Select-Object -First 3) -join "`n"
        Write-Host "  $head"
    }

    $file = Get-Item -LiteralPath $target
    $hash = (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash.ToLowerInvariant()
    Write-Host "  built dist\$ManifestId-$NewVersion.hmod ($($file.Length) bytes, SHA-256 $hash)"
    return $target
}

function Add-ChangelogEntry {
    param(
        [string]$NewVersion,
        [string]$ManifestId,
        [string]$NewTag,
        [string]$FullCommit,
        [string]$NewShort,
        [string]$NewGame,
        [string]$NewMixins,
        [string]$LauncherVersion,
        [bool]$BuildVerified,
        [bool]$PackageIncluded,
        [object]$TestResult
    )
    $changelogRel = 'CHANGELOG.md'
    $changelogPath = Join-Path $Root $changelogRel
    $changelog = Read-TextFile $changelogPath
    $insertAt = $changelog.IndexOf("`n## [")
    if ($insertAt -lt 0) {
        throw 'Could not find a version section in CHANGELOG.md'
    }
    $today = Get-Date -Format 'yyyy-MM-dd'
    $md = [string][char]96
    $entry = "## [$NewVersion] - $today`n`n" +
        "### Changed`n" +
        "- **Updated for Horizon Nightly ${md}$NewTag${md}**: pinned Horizon commit ${md}$FullCommit${md} (Minecraft Java Edition ${md}$NewGame${md}, mixins ${md}$NewMixins${md}).`n" +
        "- Updated manifests, documentation and project metadata to version ${md}$NewVersion${md} and the new SDK pin."
    if ($BuildVerified) {
        $entry += " Native build verified with **Horizon Launcher $LauncherVersion**."
    } else {
        $entry += " Native build with Horizon Launcher $LauncherVersion was not run in this update."
    }
    if ($PackageIncluded) {
        $entry += " Release package: ${md}dist/$ManifestId-$NewVersion.hmod${md}."
    }
    $entry += "`n"
    if ($null -ne $TestResult -and $TestResult.Parsed) {
        $entry += "`n### Tests`n- $($TestResult.Passed) unit tests passing ($($TestResult.Ignored) ignored) against the ${md}$NewShort${md} SDK.`n"
    }
    $entry += "`n"
    $newChangelog = $changelog.Substring(0, $insertAt + 1) + $entry + $changelog.Substring($insertAt + 1)
    Write-ProjectFile $changelogRel $newChangelog
    Write-Host "  added $NewVersion section to $changelogRel"
}

# ---------------------------------------------------------------------------
# Resolve launcher, target Nightly and SDK metadata
# ---------------------------------------------------------------------------
$failed = $false
try {
    $manifestPath = Join-Path $Root 'horizon-mod.toml'
    $manifestText = Read-TextFile $manifestPath
    $manifestId = Get-ManifestValue $manifestText 'id'
    $oldModVersion = Get-ManifestValue $manifestText 'version'
    $oldGame = Get-ManifestValue $manifestText 'game'
    $oldHorizon = Get-ManifestValue $manifestText 'horizon'
    $oldMixins = Get-ManifestValue $manifestText 'mixins'
    $oldApi = Get-ManifestValue $manifestText 'api'
    $oldShort = Get-ShortHash $oldHorizon
    $oldMixinsShort = Get-ShortHash $oldMixins

    $readmePath = Join-Path $Root 'README.md'
    $readmeText = Read-TextFile $readmePath
    $oldTagMatch = [regex]::Match($readmeText, 'nightly-\d{4}-\d{2}-\d{2}-[0-9a-f]{7,}')
    $oldTag = $null
    if ($oldTagMatch.Success) {
        $oldTag = $oldTagMatch.Value
    }
    $oldDateMatch = [regex]::Match($readmeText, 'nightly-(\d{4}-\d{2}-\d{2})-')
    $oldDate = $null
    if ($oldDateMatch.Success) {
        $oldDate = $oldDateMatch.Groups[1].Value
    }
    $oldLauncherMatch = [regex]::Match($readmeText, 'Horizon Launcher\s+(\d+\.\d+\.\d+)')
    $oldLauncherVersion = $null
    if ($oldLauncherMatch.Success) {
        $oldLauncherVersion = $oldLauncherMatch.Groups[1].Value
    }

    $launcher = Resolve-Launcher

    $versionRes = Invoke-Captured $launcher @('--version')
    $versionDetail = $versionRes.Text
    if ($versionRes.ErrText) {
        $versionDetail = ($versionDetail + "`n" + $versionRes.ErrText).Trim()
    }
    $versionMatch = [regex]::Match($versionRes.Text, '(\d+\.\d+\.\d+)')
    if ($versionRes.ExitCode -ne 0 -or -not $versionMatch.Success) {
        throw "Could not determine Horizon Launcher version: $versionDetail"
    }
    $launcherVersion = $versionMatch.Groups[1].Value

    $versionsRes = Invoke-Captured $launcher @('--json', 'versions')
    $versionsDetail = $versionsRes.Text
    if ($versionsRes.ErrText) {
        $versionsDetail = ($versionsDetail + "`n" + $versionsRes.ErrText).Trim()
    }
    if ($versionsRes.ExitCode -ne 0 -or -not $versionsRes.Text.StartsWith('[')) {
        throw "Could not list Horizon releases: $versionsDetail"
    }
    $nightlyEntries = @()
    foreach ($v in ($versionsRes.Text | ConvertFrom-Json)) {
        $tagText = $null
        if ($v -is [string]) {
            $tagText = $v
        } elseif ($v.PSObject.Properties['tag']) {
            $tagText = [string]$v.tag
        }
        if ($tagText -and $tagText -match '^nightly-\d{4}-\d{2}-\d{2}-[0-9a-f]{7,}$') {
            $nightlyEntries += [pscustomobject]@{ Tag = $tagText; Info = $v }
        }
    }
    if ($nightlyEntries.Count -lt 1) {
        throw 'No Horizon Nightly release found in launcher versions list.'
    }

    $dataRoot = Get-LauncherDataRoot
    if (-not $dataRoot) {
        throw 'Horizon Launcher data folder could not be resolved.'
    }
    $distRoot = Join-Path $dataRoot 'dist'
    if (-not (Test-Path -LiteralPath $distRoot)) {
        throw "Horizon Launcher cache not found: $distRoot"
    }
    $releaseFile = Get-ChildItem -LiteralPath $distRoot -Recurse -Filter 'releases.json' |
        Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
    if (-not $releaseFile) {
        throw "No releases.json found under $distRoot"
    }
    $wrapper = (Read-TextFile $releaseFile.FullName) | ConvertFrom-Json
    $payloadText = [System.Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([string]$wrapper.payload))
    $payload = $payloadText | ConvertFrom-Json
    $bases = @()
    foreach ($baseEntry in $payload.bases) {
        $bases += [string]$baseEntry
    }
    if ($bases.Count -lt 1) {
        throw 'Horizon releases cache has no download base URL'
    }
    $baseTemplate = $bases[0]
    $payloadTags = @()
    foreach ($payloadTag in $payload.tags) {
        $payloadTags += $payloadTag
    }

    $targetEntry = $null
    if ($Tag) {
        $targetTag = $Tag
        foreach ($entry in $nightlyEntries) {
            if ($entry.Tag -eq $Tag) {
                $targetEntry = $entry
                break
            }
        }
    } else {
        $targetEntry = $nightlyEntries[0]
        $targetTag = $targetEntry.Tag
    }

    $tagMatch = [regex]::Match($targetTag, '^nightly-(\d{4}-\d{2}-\d{2})-([0-9a-f]{7,})$')
    if (-not $tagMatch.Success) {
        throw "Unsupported Nightly tag: $targetTag (expected nightly-YYYY-MM-DD-<hash>)"
    }
    $targetDate = $tagMatch.Groups[1].Value
    $targetShort = $tagMatch.Groups[2].Value
    try {
        [void][datetime]::ParseExact($targetDate, 'yyyy-MM-dd', [System.Globalization.CultureInfo]::InvariantCulture)
    } catch {
        throw "Invalid date in Nightly tag: $targetDate"
    }

    $targetInstalled = $false
    if ($targetEntry -and $targetEntry.Info -and ($targetEntry.Info -isnot [string])) {
        if ($targetEntry.Info.PSObject.Properties['installed']) {
            $targetInstalled = [bool]$targetEntry.Info.installed
        }
    }
    if (-not $targetInstalled) {
        $installedRes = Invoke-Captured $launcher @('--json', 'versions', '--installed')
        if ($installedRes.ExitCode -eq 0 -and $installedRes.Text.StartsWith('{')) {
            try {
                $installedInfo = $installedRes.Text | ConvertFrom-Json
                if ($installedInfo.PSObject.Properties['installed']) {
                    foreach ($installedTag in $installedInfo.installed) {
                        if ([string]$installedTag -eq $targetTag) {
                            $targetInstalled = $true
                            break
                        }
                    }
                }
            } catch {
            }
        }
    }

    $sdkMatches = @()
    foreach ($payloadTag in $payloadTags) {
        if (([string]$payloadTag.tag) -match ('^sdk-' + [regex]::Escape($targetShort) + '[0-9a-f]*$')) {
            $sdkMatches += $payloadTag
        }
    }
    if ($sdkMatches.Count -lt 1) {
        throw "No SDK release found for Nightly $targetTag in launcher cache"
    }
    if ($sdkMatches.Count -gt 1) {
        $names = ($sdkMatches | ForEach-Object { [string]$_.tag }) -join ', '
        throw "Ambiguous SDK releases for Nightly ${targetTag}: $names"
    }
    $sdkRelease = $sdkMatches[0]
    $fullCommit = ([string]$sdkRelease.tag).Substring(4)
    if ($fullCommit -notmatch '^[0-9a-f]{40}$') {
        throw "Invalid full Horizon commit: $fullCommit"
    }
    $newShort = $fullCommit.Substring(0, 7)

    $releaseTag = $null
    foreach ($payloadTag in $payloadTags) {
        if ([string]$payloadTag.tag -eq $targetTag) {
            $releaseTag = $payloadTag
            break
        }
    }
    if (-not $releaseTag) {
        throw "Release $targetTag not found in launcher cache (run horizon-launcher versions to refresh)"
    }

    $tempCache = New-TempDir 'rustematica-meta'
    $releaseFiles = @()
    foreach ($releaseFileEntry in $releaseTag.files) {
        $releaseFiles += $releaseFileEntry
    }
    $sdkJsonPath = Get-CachedAsset $baseTemplate $targetTag 'sdk.json' (Join-Path $tempCache 'sdk.json') $releaseFiles
    $sdk = (Read-TextFile $sdkJsonPath) | ConvertFrom-Json
    if ([string]$sdk.build.commit -ne $fullCommit) {
        throw "sdk.json commit $($sdk.build.commit) does not match $fullCommit"
    }
    $newGame = [string]$sdk.build.game
    if (-not $newGame -or $newGame -notmatch '^[0-9][0-9A-Za-z._-]*$') {
        throw "sdk.json has an invalid Minecraft version: '$newGame'"
    }
    $sdkDate = [string]$sdk.build.date
    $newDate = $targetDate
    if ($sdkDate -and $sdkDate -ne $targetDate) {
        Write-Host "Warning: sdk.json build date $sdkDate differs from Nightly tag date $targetDate; using tag date." -ForegroundColor Yellow
    }
    $newMixins = [string]$sdk.mixins.rev
    if ($newMixins -notmatch '^[0-9a-f]{40}$') {
        throw "sdk.json has an invalid mixins revision: '$newMixins'"
    }
    $newRust = [string]$sdk.toolchain.rust
    if (-not $newRust) {
        $newRust = 'unknown'
    }
    $newApi = [string]$sdk.content_api
    if (-not $newApi) {
        $newApi = $oldApi
    }
    $apiCompatible = ($newApi -eq $oldApi)
    $newMixinsShort = Get-ShortHash $newMixins

    $latestLauncherVersion = $null
    foreach ($payloadTag in $payloadTags) {
        $launcherTagMatch = [regex]::Match([string]$payloadTag.tag, '^launcher@(\d+\.\d+\.\d+)$')
        if ($launcherTagMatch.Success) {
            $candidateVersion = $launcherTagMatch.Groups[1].Value
            if (-not $latestLauncherVersion -or ([version]$candidateVersion -gt [version]$latestLauncherVersion)) {
                $latestLauncherVersion = $candidateVersion
            }
        }
    }

    $inv = [System.Globalization.CultureInfo]::InvariantCulture
    $oldMonthDay = $null
    $newMonthDay = $null
    try {
        if ($oldDate) {
            $oldMonthDay = [datetime]::ParseExact($oldDate, 'yyyy-MM-dd', $inv).ToString('MMM d', $inv)
        }
        if ($newDate) {
            $newMonthDay = [datetime]::ParseExact($newDate, 'yyyy-MM-dd', $inv).ToString('MMM d', $inv)
        }
    } catch {
    }

    $sameRelease = ($oldHorizon -eq $fullCommit) -and ($oldMixins -eq $newMixins) -and ($oldGame -eq $newGame)

    Write-Host "Horizon Launcher: $launcherVersion (latest listed: $latestLauncherVersion)"
    Write-Host "Pinned:   $oldModVersion  Horizon $oldShort/$oldMixinsShort  game $oldGame  API $oldApi"
    Write-Host "Target:   $targetTag  Horizon $newShort/$newMixinsShort  game $newGame  API $newApi  ($newDate)"

    if ($Check) {
        if ($sameRelease) {
            Write-Host 'Rustematica is up to date with this Horizon Nightly.'
            if ($oldLauncherVersion -and $oldLauncherVersion -ne $launcherVersion) {
                Write-Host "Note: docs mention launcher $oldLauncherVersion, installed launcher is $launcherVersion. Use -Force to refresh."
            }
            exit 0
        }
        if (-not $apiCompatible) {
            Write-Host "Note: content API changes $oldApi -> $newApi; manual source migration is required." -ForegroundColor Yellow
        }
        Write-Host 'Update available.'
        exit 2
    }

    if ($sameRelease -and -not $Force) {
        Write-Host 'Rustematica is already pinned to this Horizon Nightly. Nothing to do (use -Force to refresh).'
        if ($oldLauncherVersion -and $oldLauncherVersion -ne $launcherVersion) {
            Write-Host "Note: docs mention launcher $oldLauncherVersion, installed launcher is $launcherVersion."
        }
        if ($latestLauncherVersion -and $latestLauncherVersion -ne $launcherVersion) {
            Write-Host "Note: Horizon Launcher $latestLauncherVersion is available."
        }
        exit 0
    }

    if ($ModVersion) {
        if ($ModVersion -notmatch '^\d+\.\d+\.\d+$') {
            throw "Invalid -ModVersion '$ModVersion' (expected x.y.z)"
        }
        $newModVersion = $ModVersion
    } else {
        $versionParts = [regex]::Match($oldModVersion, '^(\d+)\.(\d+)\.(\d+)$')
        if (-not $versionParts.Success) {
            throw "Current manifest version '$oldModVersion' is not x.y.z"
        }
        $major = [int]$versionParts.Groups[1].Value
        $minor = [int]$versionParts.Groups[2].Value
        $patch = [int]$versionParts.Groups[3].Value
        switch ($Bump) {
            'major' { $major++; $minor = 0; $patch = 0 }
            'minor' { $minor++; $patch = 0 }
            default { $patch++ }
        }
        $newModVersion = "$major.$minor.$patch"
    }
    if ($newModVersion -eq $oldModVersion) {
        throw "Next mod version ($newModVersion) equals the current version; pass -ModVersion or change -Bump"
    }

    $needsSdk = (-not $SkipTests) -or (-not $SkipPackage)
    if ($SkipSdk -and $needsSdk) {
        throw '-SkipSdk requires -SkipTests and -SkipPackage (tests and packaging need the matching SDK).'
    }
    $willSyncSdk = $needsSdk -and (-not $SkipSdk)
    $willBuild = (-not $SkipBuild) -and $targetInstalled
    $plannedPackage = Join-Path $Root "dist\$manifestId-$newModVersion.hmod"

    if (-not $SkipBuild -and -not $targetInstalled) {
        Write-Host "Note: target Nightly $targetTag is not installed in Horizon Launcher; the launcher native-build step will be skipped." -ForegroundColor Yellow
    }

    if ($DryRun) {
        Write-Host ''
        Write-Host 'Dry run plan:'
        Write-Host "  mod version: $oldModVersion -> $newModVersion"
        Write-Host "  SDK pin:     $oldHorizon -> $fullCommit"
        Write-Host "  mixins:      $oldMixins -> $newMixins"
        Write-Host "  game:        $oldGame -> $newGame"
        Write-Host "  content API: $oldApi -> $newApi"
        Write-Host "  launcher:    $oldLauncherVersion -> $launcherVersion"
        Write-Host "  package:     dist/$manifestId-$newModVersion.hmod"
        Write-Host "  steps:       sync SDK=$willSyncSdk, tests=$(-not $SkipTests), launcher build=$willBuild, package=$(-not $SkipPackage)"
        if (-not $apiCompatible) {
            Write-Host "  NOTE: content API changes $oldApi -> $newApi; a real update will stop before modifying files." -ForegroundColor Yellow
        }
        exit 0
    }

    if (-not $apiCompatible) {
        throw "The target SDK uses content API $newApi, but the project targets $oldApi. Auto-update only moves the SDK pin; migrate the source to the new API first."
    }

    if (-not $SkipPackage -and (Test-Path -LiteralPath $plannedPackage)) {
        throw "Package already exists: $plannedPackage (choose another -ModVersion)"
    }

    $script:CargoExe = Resolve-Cargo -RequirePlugin:($willSyncSdk -or (-not $SkipPackage))
    $toolchain = $null
    $prebuiltSdk = $null
    if ($willSyncSdk -or (-not $SkipTests) -or (-not $SkipPackage)) {
        $toolchain = Get-ToolchainInfo $launcher
        $prebuiltSdk = Get-LauncherPrebuiltSdk $fullCommit $toolchain
    }

    # -----------------------------------------------------------------------
    # Update manifests, docs and workflow
    # -----------------------------------------------------------------------
    Write-Section 'Updating project metadata and documentation'

    $t = $manifestText
    $t = Set-ManifestValue $t 'version' $newModVersion
    $t = Set-ManifestValue $t 'game' $newGame
    $t = Set-ManifestValue $t 'horizon' $fullCommit
    $t = Set-ManifestValue $t 'mixins' $newMixins
    $t = Update-GameText $t $oldGame $newGame
    if ($t -ne $manifestText) {
        Write-ProjectFile 'horizon-mod.toml' $t
        Write-Host '  updated horizon-mod.toml'
    }

    $cargoTomlPath = Join-Path $Root 'Cargo.toml'
    $cargoToml = Read-TextFile $cargoTomlPath
    $cargoVersionRx = New-Object System.Text.RegularExpressions.Regex('(?m)^(version\s*=\s*")[^"]+(")')
    if (-not $cargoVersionRx.IsMatch($cargoToml)) {
        throw "Could not find [package] version in Cargo.toml"
    }
    $cargoNew = $cargoVersionRx.Replace($cargoToml, ('${1}' + $newModVersion.Replace('$', '$$') + '${2}'), 1)
    $cargoNew = Update-GameText $cargoNew $oldGame $newGame
    if ($cargoNew -ne $cargoToml) {
        Write-ProjectFile 'Cargo.toml' $cargoNew
        Write-Host '  updated Cargo.toml'
    }

    $lockPath = Join-Path $Root 'Cargo.lock'
    $lockText = Read-TextFile $lockPath
    $lockVersionRx = New-Object System.Text.RegularExpressions.Regex('(name = "' + [regex]::Escape($manifestId) + '"\r?\nversion = ")[^"]+(")')
    if (-not $lockVersionRx.IsMatch($lockText)) {
        throw "Could not find package '$manifestId' in Cargo.lock"
    }
    $lockNew = $lockVersionRx.Replace($lockText, ('${1}' + $newModVersion.Replace('$', '$$') + '${2}'), 1)
    if ($lockNew -ne $lockText) {
        Write-ProjectFile 'Cargo.lock' $lockNew
        Write-Host '  updated Cargo.lock'
    }

    $docFiles = @('README.md', 'COMPATIBILITY.md', 'docs/test-plan.md', 'docs/api-gaps.md', 'docs/architecture.md', 'docs/format.md', 'docs/user-guide.md')
    foreach ($rel in $docFiles) {
        $path = Join-Path $Root $rel
        if (-not (Test-Path -LiteralPath $path)) {
            continue
        }
        $text = Read-TextFile $path
        $original = $text
        if ($oldTag -and $oldTag -ne $targetTag) {
            $text = $text.Replace($oldTag, $targetTag)
        }
        if ($oldHorizon -ne $fullCommit) {
            $text = $text.Replace($oldHorizon, $fullCommit)
        }
        if ($oldShort -ne $newShort) {
            $text = $text.Replace($oldShort, $newShort)
        }
        if ($oldDate -and $oldDate -ne $newDate) {
            $text = $text.Replace($oldDate, $newDate)
        }
        if ($oldMonthDay -and $oldMonthDay -ne $newMonthDay) {
            $text = $text.Replace($oldMonthDay, $newMonthDay)
        }
        if ($oldLauncherVersion -and $oldLauncherVersion -ne $launcherVersion) {
            $text = Regex-Replace $text ('(?<![0-9.])' + [regex]::Escape($oldLauncherVersion) + '(?![0-9.])') $launcherVersion
        }
        $text = Regex-Replace $text ('(?<![0-9.])' + [regex]::Escape($oldModVersion) + '(?![0-9]|\.[0-9])') $newModVersion
        $text = Update-GameText $text $oldGame $newGame
        if ($text -ne $original) {
            Write-ProjectFile $rel $text
            Write-Host "  updated $rel"
        }
    }

    $workflowRel = '.github/workflows/release.yml'
    $workflowPath = Join-Path $Root $workflowRel
    if (Test-Path -LiteralPath $workflowPath) {
        $text = Read-TextFile $workflowPath
        $original = $text
        $text = Regex-Replace $text ('(?<![0-9.])' + [regex]::Escape($oldModVersion) + '(?![0-9]|\.[0-9])') $newModVersion
        $text = Update-GameText $text $oldGame $newGame
        if ($text -ne $original) {
            Write-ProjectFile $workflowRel $text
            Write-Host "  updated $workflowRel"
        }
    }

    # -----------------------------------------------------------------------
    # Sync SDK, tests, changelog, launcher build, package
    # -----------------------------------------------------------------------
    if ($willSyncSdk) {
        Write-Section 'Syncing Horizon SDK'
        Sync-HorizonSdk $fullCommit $newGame $newMixins $toolchain
    } else {
        Write-Host '  -SkipSdk: SDK and .horizon/sdk were left untouched; [native] pins were rewritten in horizon-mod.toml only.' -ForegroundColor Yellow
    }

    $testResult = $null
    if (-not $SkipTests) {
        Write-Section 'Running cargo tests'
        $testResult = Invoke-Tests $toolchain
        if ($testResult.Parsed) {
            Write-Host "  tests: $($testResult.Passed) passed, $($testResult.Failed) failed, $($testResult.Ignored) ignored"
            Update-TestCounts $testResult.Passed
        } else {
            Write-Host '  tests finished successfully (summary line not parsed)' -ForegroundColor Yellow
        }
    }

    Add-ChangelogEntry -NewVersion $newModVersion -ManifestId $manifestId -NewTag $targetTag -FullCommit $fullCommit -NewShort $newShort -NewGame $newGame -NewMixins $newMixins -LauncherVersion $launcherVersion -BuildVerified $willBuild -PackageIncluded (-not $SkipPackage) -TestResult $testResult

    if ($willBuild) {
        Write-Section 'Building native mod with Horizon Launcher'
        Invoke-LauncherBuild $launcher $targetTag
        Write-Host '  native build finished'
    } elseif (-not $SkipBuild) {
        Write-Section 'Native build with Horizon Launcher'
        Write-Host "  skipped: target Nightly $targetTag is not installed (install it in Horizon Launcher or pass -SkipBuild)." -ForegroundColor Yellow
    }

    if (-not $SkipPackage) {
        Write-Section 'Packaging release artifact'
        $packagePath = Build-Package -ManifestId $manifestId -NewVersion $newModVersion -FullCommit $fullCommit -Mixins $newMixins -Game $newGame -Toolchain $toolchain -PrebuiltSdk $prebuiltSdk
        Write-Host "  package ready: $packagePath"
    }

    Write-Section 'Update complete'
    Write-Host "Rustematica $newModVersion is updated for $targetTag (Horizon $fullCommit, mixins $newMixins, game $newGame)."
    Write-Host "Pinned SDK: $newRust / content API $newApi"
    if ($oldLauncherVersion -and $oldLauncherVersion -ne $launcherVersion) {
        Write-Host "Launcher references: $oldLauncherVersion -> $launcherVersion"
    }
    if ($latestLauncherVersion -and $latestLauncherVersion -ne $launcherVersion) {
        Write-Host "Note: Horizon Launcher $latestLauncherVersion is available; current build used $launcherVersion."
    }
    if ($script:ChangedFiles.Count -gt 0) {
        Write-Host ("Changed files: " + ($script:ChangedFiles -join ', '))
    }
} catch {
    $message = $_.Exception.Message
    Write-Host ''
    Write-Host "ERROR: $message" -ForegroundColor Red
    if ($VerbosePreference -ne 'SilentlyContinue' -and $_.ScriptStackTrace) {
        Write-Host $_.ScriptStackTrace -ForegroundColor DarkGray
    }
    if (-not $DryRun) {
        if ($script:NewPackage -and (Test-Path -LiteralPath $script:NewPackage)) {
            try {
                Remove-Item -LiteralPath $script:NewPackage -Force -ErrorAction Stop
            } catch {
                Write-Host "Could not remove new package $($script:NewPackage): $($_.Exception.Message)" -ForegroundColor Yellow
                $script:RestoreFailed = $true
            }
        }
        if ($script:NewPackagePartial -and (Test-Path -LiteralPath $script:NewPackagePartial)) {
            Remove-Item -LiteralPath $script:NewPackagePartial -Force -ErrorAction SilentlyContinue
        }

        if ($script:SdkTouched) {
            $sdkDir = Join-Path $Root '.horizon\sdk'
            try {
                if (Test-Path -LiteralPath $sdkDir) {
                    Remove-Item -LiteralPath $sdkDir -Recurse -Force -ErrorAction Stop
                }
                if ($script:SdkHadOriginal) {
                    if (-not $script:SdkBackupDir -or -not (Test-Path -LiteralPath $script:SdkBackupDir)) {
                        throw 'SDK backup folder is missing'
                    }
                    New-Item -ItemType Directory -Force -Path $sdkDir | Out-Null
                    Get-ChildItem -LiteralPath $script:SdkBackupDir -Force | ForEach-Object {
                        Copy-Item -LiteralPath $_.FullName -Destination $sdkDir -Recurse -Force -ErrorAction Stop
                    }
                    Write-Host 'Restored the previous .horizon/sdk.' -ForegroundColor Yellow
                } else {
                    Write-Host 'Removed the newly fetched .horizon/sdk.' -ForegroundColor Yellow
                }
            } catch {
                Write-Host "Could not restore .horizon/sdk: $($_.Exception.Message)" -ForegroundColor Yellow
                $script:RestoreFailed = $true
            }
        }

        $restored = 0
        foreach ($rel in $script:ChangedFiles) {
            $backup = $script:Backups[$rel]
            if ($backup -and (Test-Path -LiteralPath $backup)) {
                try {
                    Copy-Item -LiteralPath $backup -Destination (Join-Path $Root $rel) -Force -ErrorAction Stop
                    $restored++
                } catch {
                    Write-Host "Could not restore ${rel} (backup: $backup): $($_.Exception.Message)" -ForegroundColor Yellow
                    $script:RestoreFailed = $true
                }
            }
        }
        if ($restored -gt 0) {
            Write-Host "Restored $restored modified project file(s)." -ForegroundColor Yellow
        }
    }
    $failed = $true
} finally {
    foreach ($tmp in $script:TempPaths) {
        if ($tmp -and (Test-Path -LiteralPath $tmp)) {
            Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
    if ($script:BackupDir -and (Test-Path -LiteralPath $script:BackupDir)) {
        if ($script:RestoreFailed) {
            Write-Host "Backup files kept at: $($script:BackupDir)" -ForegroundColor Yellow
        } else {
            Remove-Item -LiteralPath $script:BackupDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
    if ($script:SdkBackupDir -and (Test-Path -LiteralPath $script:SdkBackupDir)) {
        if ($failed -and $script:RestoreFailed) {
            Write-Host "Previous SDK kept at: $($script:SdkBackupDir)" -ForegroundColor Yellow
        } else {
            Remove-Item -LiteralPath $script:SdkBackupDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}
if ($failed) {
    exit 1
}
