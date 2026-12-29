#Requires -Version 7.0
# Called by verify.py in a new temporary directory. No personal documents are opened or saved.
param(
    [Parameter(Mandatory)][ValidateSet('MS','WPS')][string]$Product,
    [Parameter(Mandatory)][ValidateSet('Create','Read')][string]$Phase,
    [Parameter(Mandatory)][string]$Work
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $Work).Path
$started = $false
if ($Product -eq 'MS') {
    if (!(Get-Process -Name POWERPNT -ErrorAction Ignore)) {
        Start-Process -FilePath "$env:ProgramFiles\Microsoft Office\Root\Office16\POWERPNT.EXE" -ArgumentList '/automation' -WindowStyle Hidden
        $started = $true
        Start-Sleep -Seconds 4
    }
    $app = New-Object -ComObject PowerPoint.Application
    if ($app.Version -ne '16.0') { throw "Wrong Office server $($app.Version)" }
} else {
    $started = !(Get-Process -Name wpp -ErrorAction Ignore)
    $app = New-Object -ComObject KWPP.Application
    if ($app.Version -eq '16.0') { throw 'Expected WPS' }
}
$hold = $null
try {
    if ($Phase -eq 'Create') {
        $p = $app.Presentations.Add(0)
        try {
            foreach ($i in 1..5) {
                $slide = $p.Slides.Add($i,12)
                $slide.Shapes.AddTextbox(1,30,20,460,40).TextFrame.TextRange.Text = "演示 $i"
            }
            $p.SaveAs("$root\$Product-source.pptx",24)
            $transition = $p.Slides.Item(3).SlideShowTransition
            $transition.EntryEffect = 1793
            $transition.SoundEffect.ImportFromFile((Join-Path $root 'original-tone.wav'))
            $transition.LoopSoundUntilNext = -1
            $p.Slides.Item(4).SlideShowTransition.SoundEffect.Type = 1
            $p.SaveAs("$root\$Product-reference.pptx",24)
        } finally {
            $p.Saved = -1
            $p.Close()
        }
        return
    }
    # Keep a presentation alive while switching files. WPS can quit after the last Close.
    if ($Product -eq 'WPS') { $hold = $app.Presentations.Add(0) }
    foreach ($file in Get-ChildItem -LiteralPath "$root\edited" -Filter '*.pptx') {
        Write-Host "$Product reading $($file.Name)"
        $prefix = "$root\$Product-$($file.BaseName)"
        $p = $app.Presentations.Open($file.FullName,-1,0,0)
        try {
            $summary = [ordered]@{ reader=$Product; version=$app.Version; build=$app.Build; pages=@() }
            foreach ($slide in $p.Slides) {
                $transition = $slide.SlideShowTransition
                $page = [ordered]@{
                    sound=$transition.SoundEffect.Type
                    loop=$transition.LoopSoundUntilNext
                    clips=@()
                    style=@()
                }
                foreach ($shape in $slide.Shapes) {
                    if ($shape.Type -eq 16) {
                        $page.clips += [int]$shape.MediaType
                        if ($Product -eq 'MS' -and $shape.MediaFormat.Length -ne 5000) {
                            throw 'Unexpected native media duration'
                        }
                    }
                    if ($shape.HasChart -eq -1) { $page.style += [int]$shape.Chart.ChartStyle }
                }
                $summary.pages += $page
                if ($page.clips.Count -or $page.style.Count) {
                    $slide.Export("$prefix-$($slide.SlideIndex).png",'PNG',960,540)
                }
            }
            $p.SaveCopyAs("$prefix.pptx",24)
            $summary | ConvertTo-Json -Depth 7 | Set-Content -Encoding utf8 "$prefix.json"
        } finally {
            $p.Close()
        }
    }
} finally {
    if ($hold) { $hold.Saved = -1; $hold.Close() }
    if ($started -and $app.Presentations.Count -eq 0) { $app.Quit() }
}
