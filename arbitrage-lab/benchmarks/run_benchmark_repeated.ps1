param(
  [int]$Runs = 31,
  [string]$Exe = "..\target\release\examples\borrow_benchmark.exe",
  [string]$WorkDir = ".\repeat-work",
  [string]$OutputCsv = ".\repeated-2026-12-25.csv",
  [string]$OutputJson = ".\repeated-2026-12-25.json"
)
$ErrorActionPreference = "Stop"
$exePath = (Resolve-Path $Exe).Path
$workPath = [IO.Path]::GetFullPath($WorkDir)
New-Item -ItemType Directory -Force -Path $workPath | Out-Null
$series = @{}
$lastRows = @{}
for ($run = 1; $run -le $Runs; $run++) {
  & $exePath $workPath | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "Benchmark executable failed on run $run" }
  $rows = Import-Csv (Join-Path $workPath "borrow-optimization-2026-12-25.csv")
  foreach ($row in $rows) {
    $key = "$($row.route)|$($row.strategy)"
    if (-not $series.ContainsKey($key)) { $series[$key] = [System.Collections.Generic.List[double]]::new() }
    $series[$key].Add([double]::Parse($row.elapsed_ms, [Globalization.CultureInfo]::InvariantCulture))
    $lastRows[$key] = $row
  }
}
function Get-Percentile([double[]]$values, [double]$p) {
  $sorted = @($values | Sort-Object)
  $index = [Math]::Max(0, [Math]::Ceiling($p * $sorted.Count) - 1)
  return [double]$sorted[$index]
}
$result = foreach ($key in ($series.Keys | Sort-Object)) {
  $parts = $key.Split('|')
  $row = $lastRows[$key]
  $times = [double[]]@($series[$key])
  $netRaw = if ([string]::IsNullOrWhiteSpace($row.net_raw)) { $null } else { [decimal]::Parse($row.net_raw, [Globalization.CultureInfo]::InvariantCulture) }
  $loanRaw = if ([string]::IsNullOrWhiteSpace($row.best_loan_raw)) { $null } else { [decimal]::Parse($row.best_loan_raw, [Globalization.CultureInfo]::InvariantCulture) }
  [pscustomobject]@{
    route = $parts[0]
    strategy = $parts[1]
    runs = $Runs
    best_loan_raw = $loanRaw
    net_profit_raw = $netRaw
    net_profit_sol_equiv_9dp = if ($null -eq $netRaw) { $null } else { [double]($netRaw / 1000000000) }
    evaluations = [int]$row.evaluations
    p50_ms = [Math]::Round((Get-Percentile $times 0.50), 4)
    p95_ms = [Math]::Round((Get-Percentile $times 0.95), 4)
    min_ms = [Math]::Round(($times | Measure-Object -Minimum).Minimum, 4)
    max_ms = [Math]::Round(($times | Measure-Object -Maximum).Maximum, 4)
    profitable = [int]$row.profitable
    reference_kind = $row.exhaustive_kind
  }
}
$result | Export-Csv -NoTypeInformation -Encoding UTF8 $OutputCsv
$meta = [pscustomobject]@{
  generated_utc = [DateTime]::UtcNow.ToString("o")
  runs_per_route_strategy = $Runs
  release_binary = $exePath
  flash_fee_assumption = "0.001% U68F60; benchmark assumption only, live uses reserve flashLoanFeeSf"
  cost_assumptions = "fixed external=0; ATA PnL=0; Jito disabled; EV disabled"
  sol_conversion = "net raw / 1e9, illustrative only if each fixture input/output raw unit is WSOL lamports"
  historical_dataset = "not used by this synthetic fixture benchmark"
  results = @($result)
}
$meta | ConvertTo-Json -Depth 8 | Set-Content -Encoding UTF8 $OutputJson
Write-Output "REPEATED_BENCHMARK_DONE runs=$Runs rows=$($result.Count)"
$result | Format-Table route,strategy,p50_ms,p95_ms,net_profit_raw,net_profit_sol_equiv_9dp,evaluations -AutoSize
