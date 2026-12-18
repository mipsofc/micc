$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$repo = 'mipsofc/micc'
if (!$env:MICC_TAG) {
    $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -TimeoutSec 15 -UserAgent Micc
    $asset = $release.assets | Where-Object name -CEQ 'Micc-Setup.exe'
    if ($release.draft -or $release.prerelease -or !$asset) { throw 'Missing stable installer' }
    Write-Output "$($release.tag_name) $($asset.digest)"
} else {
    $url = "https://github.com/$repo/releases/download/$env:MICC_TAG/Micc-Setup.exe"
    $file = Join-Path ([IO.Path]::GetTempPath()) ("Micc-" + [guid]::NewGuid() + '.exe')
    try {
        Invoke-WebRequest -UseBasicParsing $url -OutFile $file -TimeoutSec 120
        if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $env:MICC_HASH) { throw 'Invalid installer' }
        Start-Process -FilePath $file
    } catch {
        Remove-Item -LiteralPath $file -ErrorAction SilentlyContinue
        throw
    }
}
