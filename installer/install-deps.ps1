# Installs yt-dlp and ffmpeg with winget, only the ones that are missing.
$links = Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Links'
function Have($name) { [bool](Get-Command $name -ErrorAction SilentlyContinue) -or (Test-Path (Join-Path $links "$name.exe")) }
if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
    Add-Type -AssemblyName System.Windows.Forms
    [void][System.Windows.Forms.MessageBox]::Show("winget was not found, so yt-dlp and ffmpeg were not installed.`nInstall them yourself (see the Siphon README), then start Siphon.", 'Siphon')
    exit 0
}
$todo = @()
if (-not (Have 'yt-dlp')) { $todo += 'yt-dlp.yt-dlp' }
if (-not (Have 'ffmpeg')) { $todo += 'Gyan.FFmpeg' }
foreach ($id in $todo) {
    winget install --id $id -e --accept-package-agreements --accept-source-agreements
}
