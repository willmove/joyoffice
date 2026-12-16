#Requires -Version 7.0
param(
    [Parameter(Mandatory)][ValidateSet('joyword','joydeck','joysheet')][string]$Product,
    [Parameter(Mandatory)][string]$Installer,
    [Parameter(Mandatory)][string]$Archive,
    [switch]$SystemIntegration,
    [switch]$KeepInstalled
)
$ErrorActionPreference = 'Stop'
$workspace = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$testRoot = Join-Path $workspace "target/installer-smoke/$Product-$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())"
$install = Join-Path $testRoot '中文 installation'
$expected = Join-Path $testRoot 'expected'
if (![IO.Path]::GetFullPath($testRoot).StartsWith((Join-Path $workspace 'target') + [IO.Path]::DirectorySeparatorChar)) { throw 'Invalid test directory' }
$title = @{joyword='JoyWord';joydeck='JoyDeck';joysheet='JoySheet'}[$Product]
if ((Get-Item -LiteralPath $Installer).VersionInfo.ProductName -cne $title) { throw "Incorrect Setup product name, expected $title" }
$registry = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$title"
$shortcut = Join-Path ([Environment]::GetFolderPath('StartMenu')) "Programs/$title/$title.lnk"
if ($SystemIntegration -and ((Test-Path -LiteralPath $registry) -or (Test-Path -LiteralPath $shortcut))) { throw 'Existing installation must not be replaced by a smoke test' }
New-Item -ItemType Directory -Path $testRoot -Force | Out-Null
$archivePath = (Resolve-Path -LiteralPath $Archive).Path
Expand-Archive -LiteralPath $archivePath -DestinationPath $expected
$payload = if ($Product -eq 'joyword') { $expected } else { Join-Path $expected ([IO.Path]::GetFileNameWithoutExtension($archivePath)) }
$arguments = @('/S')
if (!$SystemIntegration) { $arguments += '/TEST' }
if (!$SystemIntegration -and $Product -eq 'joysheet') {
    # Emulate the existing directory and /D argument used by the v0.5.0 updater.
    $install = Join-Path $install 'Joysheet'
    New-Item -ItemType Directory -Path $install -Force | Out-Null
    New-Item -ItemType File -Path (Join-Path $install '.joysheet-install-smoke') | Out-Null
}
$arguments += "/D=$install"
$process = Start-Process -FilePath (Resolve-Path -LiteralPath $Installer).Path -ArgumentList $arguments -WindowStyle Hidden -PassThru -Wait
if ($process.ExitCode -ne 0) { throw "Installer failed: $($process.ExitCode)" }
if (!$SystemIntegration -and $Product -eq 'joysheet') {
    $parent = Split-Path -LiteralPath $install
    if ((Get-ChildItem -LiteralPath $parent -Directory).Name -cnotcontains $title) { throw 'Incorrect JoySheet installation directory casing' }
    $install = Join-Path $parent $title
}
foreach ($file in Get-ChildItem -LiteralPath $payload -Recurse -File) {
    $relative = [IO.Path]::GetRelativePath($payload, $file.FullName)
    $installed = Join-Path $install $relative
    if (!(Test-Path -LiteralPath $installed) -or (Get-FileHash -LiteralPath $installed).Hash -ne (Get-FileHash -LiteralPath $file.FullName).Hash) { throw "Installed payload differs: $relative" }
}
if (!(Test-Path -LiteralPath (Join-Path $install 'INSTALLER-INFO.json'))) { throw 'Missing installer provenance' }
$provenance = Get-Content -LiteralPath (Join-Path $install 'INSTALLER-INFO.json') -Raw | ConvertFrom-Json
if (!$provenance.appLocalRuntime -or !(Test-Path -LiteralPath (Join-Path $install 'vcruntime140.dll'))) { throw 'Missing app-local VC++ runtime' }
foreach ($entry in $provenance.appLocalRuntime.sha256.PSObject.Properties) {
    $runtimePath = Join-Path $install $entry.Name
    if ((Get-FileHash -LiteralPath $runtimePath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $entry.Value) { throw 'App-local runtime digest differs' }
}
if ($SystemIntegration) {
    $registration = Get-ItemProperty -LiteralPath $registry
    if ($registration.DisplayName -cne "$title $($provenance.version)" -or $registration.InstallLocation -ne $install -or !(Test-Path -LiteralPath $shortcut)) { throw 'Incorrect registry entry or missing Start menu shortcut' }
} elseif (!(Test-Path -LiteralPath (Join-Path $install ".$Product-install-smoke"))) { throw 'Missing isolated test marker' }
& (Join-Path $install "$Product-cli.exe") --help *> (Join-Path $testRoot 'installed-cli.log')
if ($LASTEXITCODE -ne 0) { throw 'Installed CLI failed' }
$sentinel = Join-Path $install 'user-owned.txt'
'preserve this unrelated file' | Set-Content -LiteralPath $sentinel
$report = @{product=$Product;installer=(Resolve-Path -LiteralPath $Installer).Path;archive=$archivePath;installation=$install;payloadMatchesArchive=$true;installedCli=$true;appLocalRuntime=$provenance.appLocalRuntime;systemIntegration=[bool]$SystemIntegration;keptInstalled=[bool]$KeepInstalled}
if (!$KeepInstalled) {
    $process = Start-Process -FilePath (Join-Path $install 'Uninstall.exe') -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait
    $deadline = [DateTime]::UtcNow.AddSeconds(30)
    while ((Test-Path -LiteralPath (Join-Path $install "$Product.exe")) -and [DateTime]::UtcNow -lt $deadline) { Start-Sleep -Milliseconds 100 }
    if ((Test-Path -LiteralPath (Join-Path $install "$Product.exe")) -or !(Test-Path -LiteralPath $sentinel)) { throw 'Uninstall failed or removed an unrelated file' }
    if ($SystemIntegration -and ((Test-Path -LiteralPath $registry) -or (Test-Path -LiteralPath $shortcut))) { throw 'Uninstall left system integration entries' }
    $report['unrelatedFilePreserved'] = $true
    $report['uninstalled'] = $true
}
$report | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $testRoot 'report.json') -Encoding utf8
$report | ConvertTo-Json
