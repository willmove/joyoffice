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
  foreach ($id in 1..54) {
    $slide=$doc.Slides.Add($doc.Slides.Count+1,12)
    $shape=$slide.Shapes.AddShape(1,0,0,96,72)
    $shape.Name="Preset $id"
    $shape.Line.Visible=0
    $shape.Fill.Patterned($id)
    $shape.Fill.ForeColor.RGB=0
    $shape.Fill.BackColor.RGB=16777215
    $slide.Export((Join-Path $dest ("preset-{0:00}.png" -f $id)),'PNG',256,192)
  }
  $doc.SaveAs((Join-Path $dest 'powerpoint-patterns.pptx'),24)
  [ordered]@{version=$app.Version; build=(Get-Item (Join-Path $app.Path 'POWERPNT.EXE')).VersionInfo.ProductVersion; slides=$doc.Slides.Count} |
    ConvertTo-Json | Set-Content (Join-Path $dest 'office.json') -Encoding utf8
} finally { $doc.Close() }
