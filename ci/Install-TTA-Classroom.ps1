<#
.SYNOPSIS
  Installs The Tech Academy AI Portal for the current Windows user. No administrator needed.

.DESCRIPTION
  - Closes any running AI Portal (or older TTA Classroom).
  - Copies the app to %LOCALAPPDATA%\Programs\TTA AI Portal as "TTA AI Portal.exe".
  - Removes an older "TTA Classroom" install it replaces (sign-in and projects are kept).
  - Adds Start menu and desktop shortcuts.
  - Registers the app under Settings > Apps > Installed apps, with an uninstaller.
  - Optionally starts the AI Portal.

  Run with -Uninstall to remove the app (your projects in C:\TTA Projects are kept).

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File Install-TTA-Classroom.ps1 -Source ".\TTA Classroom.exe" -Launch
#>
[CmdletBinding()]
param(
    [string]$Source = (Join-Path $PSScriptRoot "TTA Classroom.exe"),
    [switch]$Launch,
    [switch]$Uninstall
)
$ErrorActionPreference = "Stop"

$name       = "The Tech Academy AI Portal"
$installDir = Join-Path $env:LOCALAPPDATA "Programs\TTA AI Portal"
$exe        = Join-Path $installDir "TTA AI Portal.exe"
$startMenu  = Join-Path ([Environment]::GetFolderPath("Programs")) "$name.lnk"
$desktop    = Join-Path ([Environment]::GetFolderPath("Desktop")) "TTA AI Portal.lnk"
$uninstKey  = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\TTAAIPortal"

# The earlier "TTA Classroom" install this app replaces.
$oldDir     = Join-Path $env:LOCALAPPDATA "Programs\TTA Classroom"
$oldLinks   = @((Join-Path ([Environment]::GetFolderPath("Programs")) "TTA Classroom.lnk"),
                (Join-Path ([Environment]::GetFolderPath("Desktop")) "TTA Classroom.lnk"))
$oldKey     = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\TTAClassroom"

function Stop-Classroom {
    Get-Process -Name "TTA AI Portal", "TTA Classroom", "tta-classroom" -ErrorAction SilentlyContinue | ForEach-Object {
        $_.CloseMainWindow() | Out-Null
        if (-not $_.WaitForExit(5000)) { $_ | Stop-Process -Force }
    }
}

if ($Uninstall) {
    Stop-Classroom
    Remove-Item -LiteralPath $startMenu, $desktop -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $uninstKey -Recurse -Force -ErrorAction SilentlyContinue
    # The uninstaller runs from a copy of this script inside $installDir, so remove the folder after it exits.
    Start-Process -WindowStyle Hidden cmd.exe -ArgumentList "/c timeout /t 2 >nul & rmdir /s /q `"$installDir`""
    Write-Host "$name was removed. Your projects in C:\TTA Projects were kept."
    return
}

if (-not (Test-Path -LiteralPath $Source)) { throw "Could not find the Classroom app at $Source" }

Write-Host "Installing $name..."
Stop-Classroom
New-Item -ItemType Directory -Force -Path $installDir | Out-Null
# Windows can hold the old exe open for a moment after the app exits.
for ($try = 1; ; $try++) {
    try { Copy-Item -LiteralPath $Source -Destination $exe -Force -ErrorAction Stop; break }
    catch { if ($try -ge 20) { throw "Close $name and run the installer again. ($($_.Exception.Message))" }; Start-Sleep -Milliseconds 500 }
}
Copy-Item -LiteralPath $PSCommandPath -Destination (Join-Path $installDir "Install-TTA-Classroom.ps1") -Force

if ((Test-Path -LiteralPath $oldDir) -or (Test-Path -LiteralPath $oldKey)) {
    Write-Host "Removing the older TTA Classroom install..."
    Remove-Item -LiteralPath $oldLinks -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $oldKey -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $oldDir -Recurse -Force -ErrorAction SilentlyContinue
}

$shell = New-Object -ComObject WScript.Shell
foreach ($path in $startMenu, $desktop) {
    $link = $shell.CreateShortcut($path)
    $link.TargetPath = $exe
    $link.WorkingDirectory = $installDir
    $link.IconLocation = "$exe,0"
    $link.Description = "Ask TTA AI, code with Codex and open school apps"
    $link.Save()
}

$version = (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
$uninstallCommand = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$installDir\Install-TTA-Classroom.ps1`" -Uninstall"
New-Item -Path $uninstKey -Force | Out-Null
$values = @{
    DisplayName = $name; DisplayVersion = "$version"; Publisher = "The Tech Academy"
    DisplayIcon = "$exe,0"; InstallLocation = $installDir; UninstallString = $uninstallCommand
}
foreach ($entry in $values.GetEnumerator()) { New-ItemProperty -Path $uninstKey -Name $entry.Key -Value $entry.Value -Force | Out-Null }
New-ItemProperty -Path $uninstKey -Name NoModify -Value 1 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $uninstKey -Name NoRepair -Value 1 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $uninstKey -Name EstimatedSize -Value ([int]((Get-Item -LiteralPath $exe).Length / 1KB)) -PropertyType DWord -Force | Out-Null

Write-Host "$name $version is installed in $installDir"
Write-Host "Open it from the Start menu or the desktop shortcut."
if ($Launch) { Start-Process -FilePath $exe -WorkingDirectory $installDir }
