#Requires -Version 7.0
# Windows-only document model test. Generates its own files in a fresh folder.
param(
    [Parameter(Mandatory)][ValidateSet('PowerPoint','WPS')][string]$Product,
    [Parameter(Mandatory)][string]$Cli,
    [string]$PowerPointExe = "$env:ProgramFiles\Microsoft Office\Root\Office16\POWERPNT.EXE"
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$Cli = (Resolve-Path -LiteralPath $Cli).Path
$root = (New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()))).FullName
Write-Host "Output $root"
$source = Join-Path $root 'source.pptx'
$edited = Join-Path $root 'edited.pptx'
$saved = Join-Path $root 'native.pptx'
$scriptFile = Join-Path $root 'commands.json'
$started = $false
if ($Product -eq 'PowerPoint') {
    # A WPS installation can own the generic ProgID even with Office installed.
    if (!(Get-Process -Name POWERPNT -ErrorAction Ignore)) {
        Start-Process -FilePath $PowerPointExe -ArgumentList '/automation' -WindowStyle Hidden
        $started = $true
        Start-Sleep -Seconds 4
    }
    $app = New-Object -ComObject PowerPoint.Application
    if ($app.Version -ne '16.0') { throw "Expected PowerPoint 16, received $($app.Version)" }
} else {
    $app = New-Object -ComObject KWPP.Application
}
try {
    $p = $app.Presentations.Add(0)
    try {
        $s = $p.Slides.Add(1, 2)
        $s.Shapes.Title.TextFrame.TextRange.Text = '项目简报'
        $s.Shapes.Item(2).TextFrame.TextRange.Text = "调研需求`r分析数据`r汇报成果"
        $p.SaveAs($source, 24)
    } finally {
        $p.Saved = -1
        $p.Close()
    }
    $items = (& $Cli inspect $source | ConvertFrom-Json).slides[0].objects
    $commands = @(
        @{command='select';page=1;shapes=@($items[1].id)}
        @{command='content';action=@{kind='add-animation';effect='fade'}}
        @{command='content';action=@{kind='animation-by-paragraph';index=0;enabled=$true}}
        @{command='select';page=1;shapes=@($items[0].id)}
    )
    $index = 0
    foreach ($effect in 'lines','arcs','turns') {
        $third = if ($effect -eq 'turns') { 'upRight' } else { 'left' }
        foreach ($direction in 'right','down',$third,'up') {
            $index++
            $commands += @{command='content';action=@{kind='add-animation';effect=$effect}}
            if ($direction -ne 'right') {
                $commands += @{command='content';action=@{kind='motion-direction';index=$index;direction=$direction}}
            }
        }
    }
    $commands | ConvertTo-Json -Depth 8 | Set-Content -Encoding utf8 $scriptFile
    & $Cli edit $source --script $scriptFile --output $edited | Out-Null
    $p = $app.Presentations.Open($edited, -1, 0, 0)
    try {
        $seq = $p.Slides.Item(1).TimeLine.MainSequence
        $effects = for ($i=1; $i -le $seq.Count; $i++) {
            $e = $seq.Item($i)
            if ($e.Timing.TriggerType -ne 1) { throw "Not on click at $i" }
            [int]$e.EffectType
        }
        if (($effects -join ',') -ne '10,10,10,149,127,120,148,143,122,136,129,121,135,142,128') {
            throw "Unexpected native effects $effects"
        }
        $p.SaveCopyAs($saved,24)
    } finally {
        $p.Close()
    }
    $back = (& $Cli content $saved | ConvertFrom-Json).slides[0].animations
    if ($back.Count -ne 13 -or $back[0].textBuild -ne 'byParagraph' -or
        ($back.presetId -join ',') -ne '10,63,42,35,64,58,37,51,44,36,50,57,43') {
        throw 'Unexpected animation build after the native save'
    }
    [ordered]@{
        product=$Product
        version=$app.Version
        build=$app.Build
        nativeEffects=$effects
        readBackPresets=$back.presetId
        textBuild=$back[0].textBuild
        cliSha256=(Get-FileHash $Cli).Hash
    } | ConvertTo-Json
} finally {
    if ($started -and $app.Presentations.Count -eq 0) { $app.Quit() }
}
