# Measures the phase 7 budgets on Windows for a built app:
#   - startup: process start -> interface mounted (app_ready), several runs;
#   - idle memory: whole process tree (app + WebView2 processes) after it settles.
#
#   pwsh scripts/measure.ps1 [-Exe target/release/musiquinhas-desktop.exe] [-Runs 5]
param(
  [string]$Exe = "target/release/musiquinhas-desktop.exe",
  [int]$Runs = 5,
  [int]$SettleSeconds = 15
)
$ErrorActionPreference = "Stop"
$Exe = (Resolve-Path $Exe).Path

function Get-Tree([int]$RootId) {
  $all = Get-CimInstance Win32_Process
  $ids = [System.Collections.Generic.List[int]]::new()
  $ids.Add($RootId)
  for ($i = 0; $i -lt $ids.Count; $i++) {
    foreach ($p in $all | Where-Object { $_.ParentProcessId -eq $ids[$i] }) { $ids.Add([int]$p.ProcessId) }
  }
  $all | Where-Object { $ids -contains [int]$_.ProcessId }
}

function Stop-Tree([int]$RootId) {
  foreach ($p in (Get-Tree $RootId)) {
    Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue
  }
}

# --- Startup -------------------------------------------------------------------------------
$times = @()
for ($r = 1; $r -le $Runs; $r++) {
  $probe = Join-Path ([IO.Path]::GetTempPath()) "mq-startup-$r.txt"
  Remove-Item $probe -ErrorAction SilentlyContinue
  $env:MUSIQUINHAS_STARTUP_PROBE = $probe
  $p = Start-Process -FilePath $Exe -PassThru
  $deadline = (Get-Date).AddSeconds(30)
  while (-not (Test-Path $probe) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 50 }
  Start-Sleep -Milliseconds 300
  Stop-Tree $p.Id
  if (Test-Path $probe) {
    $parts = (Get-Content $probe).Split(" ")
    $times += [int]$parts[0]
    Write-Output ("  execução {0}: {1} ms (backend pronto em {2} ms, página carregada em {3} ms)" -f $r, $parts[0], $parts[1], $parts[2])
  } else { Write-Warning "run ${r}: no probe" }
  Remove-Item Env:MUSIQUINHAS_STARTUP_PROBE
  Start-Sleep -Seconds 3
}
$sorted = $times | Sort-Object
$median = $sorted[[int][Math]::Floor($sorted.Count / 2)]
Write-Output ("Abertura (ms): primeira {0}, mediana {1}, todas [{2}]" -f $times[0], $median, ($times -join ", "))

# --- Idle memory ---------------------------------------------------------------------------
$p = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds $SettleSeconds
$tree = Get-Tree $p.Id
$ws = ($tree | Measure-Object -Property WorkingSetSize -Sum).Sum / 1MB
$priv = 0
foreach ($t in $tree) {
  $proc = Get-Process -Id $t.ProcessId -ErrorAction SilentlyContinue
  if ($proc) { $priv += $proc.PrivateMemorySize64 }
}
$priv = $priv / 1MB
Write-Output ("Memória em repouso ({0} processos): working set {1:N0} MB, privada {2:N0} MB" -f $tree.Count, $ws, $priv)
foreach ($t in $tree | Sort-Object WorkingSetSize -Descending) {
  Write-Output ("  {0,-28} {1,6:N0} MB" -f $t.Name, ($t.WorkingSetSize / 1MB))
}
Stop-Tree $p.Id
