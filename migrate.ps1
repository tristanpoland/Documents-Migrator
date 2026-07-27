[CmdletBinding()]
param([switch]$Uninstall)

$script:configPath = Join-Path $PSScriptRoot '.migrate-docs-config.json'

# --- helpers ---
function Test-Admin {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Restart-Elevated {
    $arg = if ($Uninstall) { '-File', "`"$PSCommandPath`"", '-Uninstall' } else { '-File', "`"$PSCommandPath`"" }
    Start-Process powershell.exe -Verb RunAs -ArgumentList $arg
    exit
}

function Select-Drive {
    $drives = Get-CimInstance Win32_LogicalDisk | Where-Object { $_.DriveType -eq 3 } | ForEach-Object {
        $root = "$($_.DeviceID)\"
        $free = if ($_.FreeSpace) { [math]::Round($_.FreeSpace / 1GB, 1) } else { 0 }
        $total = if ($_.Size) { [math]::Round($_.Size / 1GB, 1) } else { 0 }
        $items = @(Get-ChildItem $root -Force -ErrorAction SilentlyContinue | Where-Object { $_.Name -notmatch '^(System Volume Information|\$Recycle\.Bin|Recovery|\$WinREAgent)$' }).Count
        [PSCustomObject]@{ Root = $root; FreeGB = $free; TotalGB = $total; Items = $items }
    }

    if (-not $drives) { Write-Error "No fixed drives found."; exit 1 }

    if ($drives.Count -eq 1) {
        $d = $drives[0]
        Write-Host "Only one fixed drive found: $($d.Root) ($($d.FreeGB) GB free)"
        return $d
    }

    Write-Host "`nAvailable drives:`n"
    for ($i = 0; $i -lt $drives.Count; $i++) {
        $d = $drives[$i]
        Write-Host "  [$($i+1)] $($d.Root)  $($d.FreeGB) GB free / $($d.TotalGB) GB total  ($($d.Items) items)"
    }

    do {
        $choice = Read-Host "`nSelect a drive number (1-$($drives.Count))"
    } while ($choice -notin 1..$drives.Count)

    $drives[$choice - 1]
}

function Get-DocsPath {
    $p = [Environment]::GetFolderPath('MyDocuments')
    if (-not $p -or -not (Test-Path $p)) { $p = Join-Path $env:USERPROFILE 'Documents' }
    $p
}

function Find-LockingProcesses {
    param([string]$Path)
    $realPath = (Resolve-Path $Path -ErrorAction SilentlyContinue).Path
    if (-not $realPath) { return @() }
    $locked = @()
    $myPid = $PID
    foreach ($p in Get-Process) {
        if ($p.Id -eq $myPid) { continue }
        try {
            if ($p.Modules.FileName -like "$realPath*") { $locked += $p }
        } catch {}
    }
    $locked | Select-Object -Unique Id, ProcessName, @{N='PID';E={$_.Id}}
}

function Stop-Lockers {
    param([string]$Path)
    Write-Host "`nStopping services that may lock Documents..." -ForegroundColor Yellow
    foreach ($svc in @('WSearch', 'StorSvc')) {
        $s = Get-Service $svc -ErrorAction SilentlyContinue
        if ($s -and $s.Status -eq 'Running') {
            Stop-Service $s -Force -ErrorAction SilentlyContinue
            Write-Host "  Stopped $svc"
        }
    }

    Write-Host "`nNOTE: Save your work in any open applications!" -ForegroundColor Yellow

    $common = @('WINWORD', 'EXCEL', 'POWERPNT', 'OUTLOOK', 'ONENOTE',
                'OneDrive', 'OneDriveUpdater', 'Teams', 'chrome', 'firefox', 'msedge',
                'Code', 'notepad++', 'sublime_text', 'slack', 'discord')
    Write-Host "`nStopping common applications..." -ForegroundColor Yellow
    foreach ($name in $common) {
        $procs = Get-Process -Name $name -ErrorAction SilentlyContinue
        foreach ($p in $procs) {
            try { $p.Kill(); Write-Host "  Killed $name (PID $($p.Id))" } catch {}
        }
    }

    Write-Host "`nChecking for other processes with handles in Documents..." -ForegroundColor Yellow
    $others = Find-LockingProcesses -Path $Path
    if ($others) {
        foreach ($p in $others) {
            try { (Get-Process -Id $p.PID).Kill(); Write-Host "  Killed $($p.ProcessName) (PID $($p.PID))" } catch {}
        }
    }

    Start-Sleep 2
}

# --- main ---

if (-not (Test-Admin)) {
    Write-Host "This script requires administrator privileges. Restarting elevated..." -ForegroundColor Yellow
    Restart-Elevated
}

$docs = Get-DocsPath
Write-Host "`nDocuments folder: $docs" -ForegroundColor Cyan

# ========== UNINSTALL ==========
if ($Uninstall) {
    if (-not (Test-Path $configPath)) { Write-Error "No migration config found at $configPath. Nothing to undo."; exit 1 }

    $cfg = Get-Content $configPath -Raw | ConvertFrom-Json
    Write-Host "`n=== Undoing migration from $(Split-Path $cfg.Destination -Leaf) ===" -ForegroundColor Yellow

    $needCopyBack = $false
    if ((Get-Item $docs -ErrorAction SilentlyContinue).LinkType -eq 'Junction') {
        $target = (Get-Item $docs).Target
        Write-Host "Removing junction at $docs -> $target" -ForegroundColor Gray
        $needCopyBack = $target -ne $cfg.OriginalPath
        Remove-Item $docs -Force
    } else {
        Write-Host "No junction found at $docs" -ForegroundColor Gray
    }

    $backupPath = "$docs.backup"
    if (Test-Path $backupPath) {
        Write-Host "Restoring original Documents from backup: $backupPath" -ForegroundColor Gray
        if (Test-Path $docs) { Remove-Item $docs -Force -Recurse -ErrorAction SilentlyContinue }
        Rename-Item $backupPath $docs
    }

    $restoreKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders'
    $restoreKeyLegacy = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders'
    if ($cfg.RegPersonalUser) {
        Set-ItemProperty -Path $restoreKey -Name 'Personal' -Value $cfg.RegPersonalUser -Type ExpandString
        Write-Host "Restored User Shell Folders\Personal -> $($cfg.RegPersonalUser)" -ForegroundColor Gray
    }
    if ($cfg.RegPersonalLegacy) {
        Set-ItemProperty -Path $restoreKeyLegacy -Name 'Personal' -Value $cfg.RegPersonalLegacy -Type ExpandString
        Write-Host "Restored Shell Folders\Personal -> $($cfg.RegPersonalLegacy)" -ForegroundColor Gray
    }

    Remove-Item $configPath -Force -ErrorAction SilentlyContinue
    Write-Host "`nMigration fully undone." -ForegroundColor Green
    exit 0
}

# ========== MIGRATE ==========
Write-Host @"

!!! WARNING !!!
This will migrate your Documents folder contents to another drive.
All applications using Documents will be forcefully closed.
A junction will be created so apps still see files at the original path.
This is undoable by running with -Uninstall.

"@ -ForegroundColor Red

$confirm = Read-Host "Type 'YES' to continue"
if ($confirm -ne 'YES') { Write-Host "Aborted."; exit 0 }

# --- select destination drive ---
$selected = Select-Drive
$destRoot = $selected.Root
Write-Host "`nSelected: $destRoot ($($selected.FreeGB) GB free)" -ForegroundColor Green

# --- determine destination path ---
$isDestDriveRoot = ($selected.Items -eq 0)
if ($isDestDriveRoot) {
    $dest = $destRoot
    Write-Host "Drive root is empty - copying contents directly to $dest" -ForegroundColor Cyan
} else {
    $dest = Join-Path $destRoot 'Documents'
    Write-Host "Drive has content - copying to $dest" -ForegroundColor Cyan
}

if (-not $isDestDriveRoot -and (Test-Path $dest)) {
    $items = @(Get-ChildItem $dest -Force -ErrorAction SilentlyContinue).Count
    if ($items -gt 0) { Write-Error "$dest already exists and is not empty. Aborting."; exit 1 }
}

# --- save original state ---
$regPath = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders'
$regPathLegacy = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders'
$regOrig = (Get-ItemProperty -Path $regPath -Name 'Personal' -ErrorAction SilentlyContinue).Personal
$regOrigLegacy = (Get-ItemProperty -Path $regPathLegacy -Name 'Personal' -ErrorAction SilentlyContinue).Personal

$cfg = @{
    Timestamp          = (Get-Date).ToString('o')
    OriginalPath       = $docs
    Destination        = $dest
    RegPersonalUser    = $regOrig
    RegPersonalLegacy  = $regOrigLegacy
    ScriptPath         = $PSCommandPath
}
$cfg | ConvertTo-Json | Set-Content $configPath -Force
Write-Host "`nSaved configuration to $configPath" -ForegroundColor Gray

# --- stop lockers ---
Stop-Lockers -Path $docs

# --- create destination ---
if (-not $isDestDriveRoot -and -not (Test-Path $dest)) {
    New-Item -ItemType Directory -Path $dest -Force | Out-Null
}

# --- copy files ---
Write-Host "`nCopying files (this may take a while)..." -ForegroundColor Yellow
$robocopyArgs = @($docs, $dest, '/E', '/COPYALL', '/DCOPY:T', '/XJ', '/R:3', '/W:5', '/NP', '/NDL')
$rp = & robocopy @robocopyArgs
if ($LASTEXITCODE -ge 8) { Write-Error "Robocopy reported errors (exit $LASTEXITCODE). Check above output."; exit 1 }
Write-Host "Copy complete." -ForegroundColor Green

# --- backup original (rename) ---
$backupDir = "$docs.backup"
if (Test-Path $backupDir) {
    Write-Host "Removing previous backup: $backupDir" -ForegroundColor Gray
    Remove-Item $backupDir -Force -Recurse -ErrorAction SilentlyContinue
}
Write-Host "Renaming original Documents to backup..." -ForegroundColor Yellow
Rename-Item $docs $backupDir
Write-Host "Renamed to $backupDir" -ForegroundColor Green

# --- create junction ---
Write-Host "Creating junction at $docs -> $dest" -ForegroundColor Yellow
$null = cmd /c mklink /J "`"$docs`"" "`"$dest`"" 2>&1
if (-not (Test-Path $docs)) { Write-Error "Failed to create junction."; exit 1 }
Write-Host "Junction created." -ForegroundColor Green

# --- update registry ---
Write-Host "Updating registry shell folder..." -ForegroundColor Yellow
Set-ItemProperty -Path $regPath -Name 'Personal' -Value $dest -Type ExpandString -Force
Set-ItemProperty -Path $regPathLegacy -Name 'Personal' -Value $dest -Type ExpandString -Force
Write-Host "Registry updated." -ForegroundColor Green

# --- restart explorer (to pick up changes) ---
Write-Host "Restarting Explorer..." -ForegroundColor Yellow
$exp = Get-Process explorer -ErrorAction SilentlyContinue
if ($exp) { $exp.Kill(); Start-Sleep 2 }

Write-Host @"

====================  MIGRATION COMPLETE  ====================
  Source: $docs.backup
  Destination: $dest
  Junction: $docs -> $dest

All apps see files at the original path.
To undo: run this script again with -Uninstall.
==============================================================

"@ -ForegroundColor Green
