param([Parameter(Mandatory)] [string] $Evidence)
$ErrorActionPreference='Stop'
$dest=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Evidence)
if (Test-Path -LiteralPath $dest) { throw "Evidence already exists: $dest" }
$null=New-Item -ItemType Directory -Path $dest
$app=New-Object -ComObject PowerPoint.Application
if ($app.Version -ne '16.0') { throw 'PowerPoint 16 is unavailable' }
$doc=$app.Presentations.Add(0)
try {
    $doc.PageSetup.SlideWidth=96
    $doc.PageSetup.SlideHeight=72
    $officeIds=1,7,29,35,49,51,52,53,54
    foreach($item in $officeIds) {
        $page=$doc.Slides.Add($doc.Slides.Count+1,12)
        $shape=$page.Shapes.AddShape(1,0,0,96,72)
        $shape.Name="Preset $item"
        $shape.Line.Visible=0
        $shape.Fill.Patterned($item)
        $shape.Fill.ForeColor.RGB=2207844
        $shape.Fill.BackColor.RGB=15060510
        foreach($dots in 1,2,3){
            $page.Export((Join-Path $dest ("pitch-{0}-preset-{1:00}.png" -f $dots,$item)), 'PNG', (128*$dots), (96*$dots))
        }
    }
    $doc.SaveAs((Join-Path $dest 'colored-patterns.pptx'),24)
    [ordered]@{version=$app.Version; build=(Get-Item (Join-Path $app.Path 'POWERPNT.EXE')).VersionInfo.ProductVersion; shapes=$officeIds} |
        ConvertTo-Json | Set-Content (Join-Path $dest 'office.json') -Encoding utf8
} finally { $doc.Close() }
