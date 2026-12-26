# Installs Weft without a window, opens a document with it, installs over it, then removes it, and
# checks what each step leaves on the computer.
#
#   scripts/test-windows-installer.ps1 -Setup Weft_0.4.0_x64-setup.exe [-Older Weft_0.3.1_x64-setup.exe]
#
# For a machine without Weft: it stops when it finds one.
param(
  [Parameter(Mandatory)][string]$Setup,
  [string]$Older,
  [string]$Name = 'Weft',
  [string]$Id = 'io.weft.desktop',
  [string]$Shot
)
$ErrorActionPreference = 'Stop'
$folder = Join-Path $env:LOCALAPPDATA $Name
$program = Join-Path $folder 'weft-desktop.exe'
$workspace = Join-Path $env:APPDATA "$Id\workspace"
$uninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$Name"
$classes = 'HKCU:\Software\Classes'
$command = "`"$program`" `"%1`""
$script:failed = 0

function Test-That([string]$what, [bool]$holds) {
  if ($holds) { Write-Host "  ok    $what" } else { Write-Host "  FAIL  $what"; $script:failed++ }
}
function Get-Default([string]$key) {
  if (Test-Path $key) { (Get-Item $key).GetValue('') }
}
function Invoke-Setup([string]$file, [string[]]$with = @('/S')) {
  $run = Start-Process $file $with -PassThru -Wait
  if ($run.ExitCode -ne 0) { throw "$file ended with $($run.ExitCode)" }
}
function Remove-Weft([string[]]$with = @('/S')) {
  # It goes on from a copy in the temporary folder, so its first process ends early.
  Invoke-Setup "$folder\uninstall.exe" $with
  $until = (Get-Date).AddSeconds(60)
  while ((Test-Path $folder) -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 250 }
}

if ((Test-Path $uninstallKey) -or (Test-Path $workspace)) {
  throw "$Name is installed or has documents here. This test is for a machine without it."
}
$before = Get-Default "$classes\.weft"

if ($Older) {
  Write-Host 'Install the older version'
  Invoke-Setup $Older
  Test-That 'it is there' (Test-Path $program)
}

Write-Host 'Install'
Invoke-Setup $Setup
$key = Get-Item $uninstallKey
$version = $key.GetValue('DisplayVersion')
Test-That "version $version is the one in the file name" ((Split-Path $Setup -Leaf) -like "*_${version}_*")
Test-That 'its program has that version' ((Get-Item $program).VersionInfo.ProductVersion -eq $version)
Test-That 'licences came with it' ((Test-Path "$folder\LICENSE.md") -and (Test-Path "$folder\THIRD-PARTY-LIBRARIES.txt"))
Test-That 'Start menu entry' (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\$Name.lnk")
Test-That '.weft files have a type and an icon' ((Get-Default "$classes\Weft.Document\DefaultIcon") -eq "$folder\document.ico" -and (Test-Path "$folder\document.ico"))
Test-That 'the type starts this Weft' ((Get-Default "$classes\Weft.Document\shell\open\command") -eq $command)
$expected = if ($before) { $before } else { 'Weft.Document' }
Test-That "the default program for .weft is $expected" ((Get-Default "$classes\.weft") -eq $expected)
Test-That 'listed under Default apps' ($null -ne (Get-ItemProperty HKCU:\Software\RegisteredApplications).$Name)

Write-Host 'Open a document'
$smoke = @("$PSScriptRoot\smoke.mjs", $program, '--id', $Id)
if ($Shot) { $smoke += '--shot', $Shot }
& node @smoke
Test-That 'a .weft file opens' ($LASTEXITCODE -eq 0)
$documents = @(Get-ChildItem "$workspace\docs" -Directory).Count
Test-That 'the document is kept' ($documents -eq 1)

Write-Host 'Install over it, while it is open'
# Opened as a double-click does it: Windows is given the file and finds the program.
if ($before) { Start-Process $program } else { Start-Process "$PSScriptRoot\..\samples\campus-hackathon-plan.weft" }
Start-Sleep 5
$open = Get-Process weft-desktop -ErrorAction SilentlyContinue | Where-Object Path -eq $program
Test-That 'Windows starts this Weft for a .weft file' ($null -ne $open)
Invoke-Setup $Setup
Test-That 'the open Weft was closed' ($open -and $open.HasExited)
Test-That 'the documents are still there' (@(Get-ChildItem "$workspace\docs" -Directory).Count -eq $documents)

Write-Host 'Remove'
Remove-Weft
Test-That 'its folder is gone' (-not (Test-Path $folder))
Test-That 'it is no longer listed' (-not (Test-Path $uninstallKey))
Test-That 'no Start menu entry' (-not (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\$Name.lnk"))
Test-That 'the file type is gone' (-not (Test-Path "$classes\Weft.Document"))
Test-That 'the default for .weft is as before' ((Get-Default "$classes\.weft") -eq $before)
Test-That 'the documents are still there' (@(Get-ChildItem "$workspace\docs" -Directory).Count -eq $documents)

Write-Host 'Another program has .weft'
New-Item "$classes\.weft" -Force | Out-Null
Set-Item "$classes\.weft" 'Other.Document'
Invoke-Setup $Setup
Test-That 'it keeps them' ((Get-Default "$classes\.weft") -eq 'Other.Document')
Test-That 'Weft is offered under Open with' ((Get-Item "$classes\.weft\OpenWithProgids").Property -contains 'Weft.Document')
Remove-Weft @('/S', '/DELETEAPPDATA')
Test-That 'it still has them after Weft is gone' ((Get-Default "$classes\.weft") -eq 'Other.Document')
Test-That 'asked to, it deletes the documents' (-not (Test-Path $workspace))
if ($before) { Set-Item "$classes\.weft" $before } else { Remove-Item "$classes\.weft" -Recurse }

if ($script:failed) { Write-Host "$script:failed checks failed"; exit 1 }
Write-Host 'All checks passed'
