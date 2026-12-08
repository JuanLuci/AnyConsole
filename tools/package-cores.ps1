# Core packages for the GitHub build of Android: one .zip per plugin + catalog.json.
#
# Each package comes from the plugin itself (cores/<name>), with no repeated data:
#   core.json   console, extensions, options and variables from AndroidManifest.xml
#   lib/        the core's .so (src/main/jniLibs/arm64-v8a, which build-core.ps1 generates)
#   system/     src/main/assets/system, if present (fonts and tables, not BIOS)
#   README.md   the core's license and where the source code is
#
# The app downloads catalog.json and the .zip files from the same place (see
# CoreStore.catalogUrl) and checks the SHA-256 of each package.
#
#   pwsh tools/package-cores.ps1 -Out out/cores [-Only mgba,dolphin]
param(
    [string]$Out = "out/cores",
    [string[]]$Only = @()
)
$ErrorActionPreference = "Stop"
# With -File, "-Only a,b" arrives as a single string.
$Only = @($Only | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$root = Split-Path -Parent $PSScriptRoot
$cores = Join-Path $root "cores"
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$ns = "http://schemas.android.com/apk/res/android"

function Pairs([string]$text) {
    $map = [ordered]@{}
    if ($text) {
        foreach ($p in $text.Split(';')) {
            $i = $p.IndexOf('=')
            if ($i -gt 0) { $map[$p.Substring(0, $i).Trim()] = $p.Substring($i + 1).Trim() }
        }
    }
    return $map
}

function Sha256([string]$path) { (Get-FileHash -Algorithm SHA256 $path).Hash.ToLowerInvariant() }

function Add-File($zip, [string]$path, [string]$name) {
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $path, $name, [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
}

$catalog = @()
foreach ($dir in Get-ChildItem $cores -Directory | Sort-Object Name) {
    $id = $dir.Name
    if ($Only.Count -gt 0 -and $Only -notcontains $id) { continue }
    $manifestPath = Join-Path $dir.FullName "src/main/AndroidManifest.xml"
    $libDir = Join-Path $dir.FullName "src/main/jniLibs/arm64-v8a"
    $lib = Get-ChildItem "$libDir/lib*.so" -ErrorAction SilentlyContinue | Where-Object { $_.Name -notlike "libanyconsole*" } | Select-Object -First 1
    if (-not (Test-Path $manifestPath) -or -not $lib) { Write-Host "sem core: $id"; continue }

    [xml]$xml = Get-Content -Raw -Encoding UTF8 $manifestPath
    $app = $xml.manifest.application
    $name = ($app.GetAttribute("label", $ns)) -replace '^AnyConsole\s+', ''
    $services = @()
    $options = [ordered]@{}
    $envVars = [ordered]@{}
    foreach ($svc in @($app.service)) {
        $meta = @{}
        foreach ($m in @($svc.'meta-data')) { $meta[$m.GetAttribute("name", $ns)] = $m.GetAttribute("value", $ns) }
        $console = $meta["com.anyconsole.core.CONSOLE"]
        if (-not $console) { continue }
        $exts = @($meta["com.anyconsole.core.EXTENSIONS"].Split(',') | ForEach-Object { $_.Trim().ToLowerInvariant() } | Where-Object { $_ })
        $services += [ordered]@{ console = $console; extensions = $exts }
        (Pairs $meta["com.anyconsole.core.OPTIONS"]).GetEnumerator() | ForEach-Object { $options[$_.Key] = $_.Value }
        (Pairs $meta["com.anyconsole.core.ENV"]).GetEnumerator() | ForEach-Object { $envVars[$_.Key] = $_.Value }
    }
    if ($services.Count -eq 0) { Write-Host "sem serviço: $id"; continue }

    # Version: the plugin's + the start of the .so hash (rebuilt core = new version).
    $gradle = Get-Content -Raw (Join-Path $dir.FullName "build.gradle.kts")
    $base = if ($gradle -match 'versionName\s*=\s*"([^"]+)"') { $Matches[1] } else { "0" }
    $libSha = Sha256 $lib.FullName
    $version = "$base+$($libSha.Substring(0, 8))"

    # License and source, from the README (Licenses section), only to show in the store.
    $readme = Join-Path $dir.FullName "README.md"
    $license = ""
    $source = ""
    if (Test-Path $readme) {
        $text = Get-Content -Raw -Encoding UTF8 $readme
        $sec = if ($text -match '(?s)## Licen\S*\s*(.*?)(\n## |\z)') { $Matches[1] } else { "" }
        # Skips the line about this module's own license (older READMEs say "deste módulo";
        # the "." instead of "ó" is there because PowerShell 5 reads this script as ANSI)
        $lines = $sec -split '\n' | Where-Object { $_ -notmatch 'this module|deste m.dulo' }
        if (($lines -join "`n") -match '\*\*([^*]+)\*\*') { $license = ($Matches[1] -replace '\s+', ' ').Trim() }
        if ($text -match '(https://github\.com/[\w.-]+/[\w.-]+)') { $source = $Matches[1] }
    }

    $systemDir = Join-Path $dir.FullName "src/main/assets/system"
    $hasSystem = Test-Path $systemDir
    $core = [ordered]@{
        format = 1; id = $id; name = $name; version = $version; library = $lib.Name
        services = $services; options = $options; env = $envVars; systemAssets = [bool]$hasSystem
        license = $license; source = $source
    }

    $zipPath = Join-Path $Out "$id.zip"
    Remove-Item -Force $zipPath -ErrorAction SilentlyContinue
    $zip = [System.IO.Compression.ZipFile]::Open($zipPath, [System.IO.Compression.ZipArchiveMode]::Create)
    try {
        $entry = $zip.CreateEntry("core.json")
        $w = New-Object System.IO.StreamWriter($entry.Open(), (New-Object System.Text.UTF8Encoding($false)))
        $w.Write(($core | ConvertTo-Json -Depth 6))
        $w.Close()
        Add-File $zip $lib.FullName "lib/$($lib.Name)"
        if (Test-Path $readme) { Add-File $zip $readme "README.md" }
        if ($hasSystem) {
            $prefix = (Resolve-Path $systemDir).Path.TrimEnd('\', '/')
            foreach ($f in Get-ChildItem -Recurse -File $systemDir) {
                $rel = $f.FullName.Substring($prefix.Length + 1).Replace('\', '/')
                Add-File $zip $f.FullName "system/$rel"
            }
        }
    } finally { $zip.Dispose() }

    $size = (Get-Item $zipPath).Length
    $catalog += [ordered]@{
        id = $id; name = $name; version = $version; file = "$id.zip"; sha256 = (Sha256 $zipPath); size = $size
        consoles = @($services | ForEach-Object { $_.console }); license = $license
    }
    Write-Host ("{0,-12} {1,-22} {2,7:N1} MB  {3}" -f $id, $version, ($size / 1MB), (($services | ForEach-Object { $_.console }) -join ','))
}

$json = [ordered]@{ format = 1; cores = $catalog } | ConvertTo-Json -Depth 6
[System.IO.File]::WriteAllText((Join-Path $Out "catalog.json"), $json, (New-Object System.Text.UTF8Encoding($false)))
Write-Host "$($catalog.Count) pacotes em $Out"
