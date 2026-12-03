param([Parameter(Mandatory)] [string] $Evidence)

$ErrorActionPreference = 'Stop'
$destination = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Evidence)
if (Test-Path -LiteralPath $destination) {
    throw "Evidence directory already exists: $destination"
}
$null = New-Item -ItemType Directory -Path $destination
$app = New-Object -ComObject PowerPoint.Application
if ($app.Version -ne '16.0') { throw 'PowerPoint 16 is unavailable' }
$doc=$app.Presentations.Add(0)
try {
 $doc.PageSetup.SlideWidth=720
 $doc.PageSetup.SlideHeight=288
 $pairs=@(
    @{name='Black-white'; first=0; last=16777215; style=2},
    @{name='Red-blue'; first=255; last=16711680; style=2},
    @{name='Blue-orange'; first=(68+114*256+196*65536); last=(237+125*256+49*65536); style=2},
    @{name='Double-stop'; first=0; last=16777215; style=2; mid=$true},
    @{name='Off-edge'; first=0; last=16777215; style=2; inset=$true},
    @{name='Transparent'; first=255; last=16711680; style=2; transparent=$true},
    @{name='Vertical'; first=0; last=16777215; style=1},
    @{name='Reverse-alpha'; first=255; last=16711680; style=2; firstAlpha=0.5},
    @{name='Equal-alpha'; first=255; last=16711680; style=2; firstAlpha=0.5; lastAlpha=0.5},
    @{name='Partial-alpha'; first=255; last=16711680; style=2; firstAlpha=0.25; lastAlpha=0.75},
    @{name='Three-alpha'; first=255; last=16711680; style=2; firstAlpha=0.25; lastAlpha=0.75; mid=$true}
 )
 foreach ($pair in $pairs) {
  $slide=$doc.Slides.Add($doc.Slides.Count+1,12)
  $shape=$slide.Shapes.AddShape(1,0,0,720,288)
  $shape.Name=$pair.name
  $shape.Line.Visible=0
  $fill=$shape.Fill
  $fill.ForeColor.RGB=$pair.first
  $fill.BackColor.RGB=$pair.last
  $fill.TwoColorGradient([int]$pair.style,1)
  $fill.GradientStops.Item(1).Color.RGB=$pair.first
  $fill.GradientStops.Item(2).Color.RGB=$pair.last
  if ($pair.mid) { $fill.GradientStops.Insert(65280,0.5) }
  if ($pair.inset) { $fill.GradientStops.Item(1).Position=0.25 }
  if ($pair.ContainsKey('firstAlpha')) { $fill.GradientStops.Item(1).Transparency=$pair.firstAlpha }
  if ($pair.ContainsKey('lastAlpha')) { $fill.GradientStops.Item(2).Transparency=$pair.lastAlpha }
  if ($pair.transparent) { $fill.GradientStops.Item(2).Transparency=0.5 }
  $slide.Export((Join-Path $destination ($pair.name+'.png')),'PNG',1440,576)
 }
 $doc.SaveAs((Join-Path $destination 'powerpoint-gradient.pptx'),24)
 [ordered]@{office=$app.Version; build=(Get-Item -LiteralPath (Join-Path $app.Path 'POWERPNT.EXE')).VersionInfo.ProductVersion; slides=$doc.Slides.Count} |
  ConvertTo-Json | Set-Content -LiteralPath (Join-Path $destination 'office.json') -Encoding utf8
} finally { $doc.Close() }
