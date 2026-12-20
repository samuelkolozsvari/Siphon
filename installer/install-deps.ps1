# Downloads yt-dlp and ffmpeg for Siphon, only the ones that are missing. No winget needed.
$Dest = Join-Path $env:LOCALAPPDATA 'Siphon\bin'
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
New-Item -ItemType Directory -Force -Path $Dest | Out-Null
function Have($name) { (Test-Path (Join-Path $Dest "$name.exe")) -or [bool](Get-Command $name -ErrorAction SilentlyContinue) }

if (-not (Have 'yt-dlp')) {
    Write-Output 'Downloading yt-dlp...'
    Invoke-WebRequest 'https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe' -OutFile (Join-Path $Dest 'yt-dlp.exe')
}
if (-not (Have 'ffmpeg')) {
    Write-Output 'Downloading ffmpeg (about 80 MB)...'
    $tmp = Join-Path $env:TEMP ('siphon-ffmpeg-' + [guid]::NewGuid())
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    try {
        $zip = Join-Path $tmp 'ffmpeg.zip'
        Invoke-WebRequest 'https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip' -OutFile $zip
        Expand-Archive $zip -DestinationPath $tmp -Force
        Get-ChildItem $tmp -Recurse -Include ffmpeg.exe, ffprobe.exe | Copy-Item -Destination $Dest -Force
    } finally {
        Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}
Write-Output 'yt-dlp and ffmpeg are ready.'
