#Requires -Version 7.0
# Run against the locally generated combinations.py corpus in a dedicated test session.
param(
    [Parameter(Mandatory)][ValidateSet('MS','WPS')][string]$Product,
    [Parameter(Mandatory)][string]$Work
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $Work).Path
$files = @(Get-ChildItem -LiteralPath $root -File -Filter '*.pptx' |
    Where-Object { $_.Name -match '^(new|reopen)-(4|5|51)-\d+\.pptx$' })
if ($files.Count -ne 46) { throw 'Expected 46 local combination samples' }
$dst = New-Item -ItemType Directory -Path (Join-Path $root $Product)
$server = if ($Product -eq 'MS') { 'PowerPoint.Application' } else { 'KWPP.Application' }
$app = New-Object -ComObject $server
Write-Output "$Product $($app.Version) $($app.Build)"
if (($Product -eq 'MS') -ne ($app.Version -eq '16.0')) {
    throw 'Unexpected COM server. Start the intended Office application first.'
}
$guard = $app.Presentations.Add(0)
try {
    foreach ($file in $files) {
        $p = $app.Presentations.Open($file.FullName, -1, 0, 0)
        try {
            $shapes = @($p.Slides.Item(1).Shapes | Where-Object { $_.HasChart -eq -1 })
            if ($shapes.Count -ne 1) { throw "Unexpected chart count in $file" }
            $chart = $shapes[0].Chart
            $record = [ordered]@{
                name = $file.BaseName
                type = $chart.ChartType
                style = $chart.ChartStyle
                color = $chart.ChartColor
            }
            $p.SaveCopyAs((Join-Path $dst.FullName $file.Name), 24)
            $record | ConvertTo-Json -Compress |
                Set-Content -LiteralPath (Join-Path $dst.FullName "$($file.BaseName).json") -Encoding utf8
        } finally {
            $p.Saved = -1
            $p.Close()
        }
    }
} finally {
    $guard.Saved = -1
    $guard.Close()
}
