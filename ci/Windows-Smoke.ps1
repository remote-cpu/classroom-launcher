[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Launcher)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$path = (Resolve-Path -LiteralPath $Launcher).Path
if ([IO.Path]::GetExtension($path) -ine '.exe') { throw 'Select the native Classroom executable.' }
Write-Output (Get-FileHash -LiteralPath $path -Algorithm SHA256)
$app = Start-Process -FilePath $path -ArgumentList '--shared' -PassThru
try {
    $until = [DateTime]::UtcNow.AddSeconds(20)
    do {
        Start-Sleep -Milliseconds 150
        $app.Refresh()
        if ($app.HasExited) { throw "Classroom exited with code $($app.ExitCode)." }
    } until ($app.MainWindowHandle -ne [IntPtr]::Zero -or [DateTime]::UtcNow -ge $until)
    if ($app.MainWindowHandle -eq [IntPtr]::Zero) { throw 'The native Classroom window did not open.' }
    $window = [Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
    $releaseNotesLabel = "What" + [char]0x2019 + "s new"
    # The top-level HWND appears before WebView2 publishes its accessibility tree.
    do {
        $names = @($window.FindAll([Windows.Automation.TreeScope]::Descendants,
                                  [Windows.Automation.Condition]::TrueCondition) |
            Where-Object { -not $_.Current.IsOffscreen } | ForEach-Object { ([string]$_.Current.Name).Trim() })
        if ($names -contains 'Continue with Google' -and $names -contains $releaseNotesLabel) { break }
        Start-Sleep -Milliseconds 200
    } until ([DateTime]::UtcNow -ge $until -or $app.HasExited)
    foreach ($text in @('Continue with Google',$releaseNotesLabel)) {
        if ($names -notcontains $text) { throw "Expected native window control was missing: $text" }
    }
    foreach ($control in @('Remember on this private PC','Sign out / switch','Search apps','TTA Store','Choose folder')) {
        if ($names -contains $control) { throw "Signed-out shared mode exposed an account control: $control" }
    }
    Write-Output 'Native startup and signed-out shared-PC controls passed.'
} finally {
    $until = [DateTime]::UtcNow.AddSeconds(15)
    while (-not $app.HasExited -and [DateTime]::UtcNow -lt $until) {
        [void]$app.CloseMainWindow()
        if ($app.WaitForExit(700)) { break }
    }
    if (-not $app.HasExited) { $app.Kill() }
}
