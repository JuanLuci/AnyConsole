# SPDX-License-Identifier: MIT
# Roda um jogo no celular sem tela e sem som (HeadlessRunner, build debug do
# shell) e baixa os frames salvos. Nada aparece na tela do aparelho: dá pra
# usar com o celular bloqueado.
#
#   powershell -ExecutionPolicy Bypass -File tools\headless\run-android.ps1 `
#       -Rom C:\roms\jogo.gba -Frames 600 -Buttons "60:+B,120:-B" -Dump "59,119" -Out jogo
#
# Botões do roteiro com os nomes do ICore (layout Android/Xbox: A embaixo).
# Num core libretro, A do ICore vira B do RetroPad (posicional).
param(
    [Parameter(Mandatory)] [string]$Rom,
    [int]$Frames = 300,
    [string]$Buttons = "",
    [string]$Dump = "",
    [string]$Out = "run",
    [string]$Core = "",
    [string]$Ref = "",
    [string]$Options = "",
    # Outros arquivos do jogo, separados por vírgula, relativos à pasta da ROM
    # (ex.: -Files "jogo.bin"). Nomes com espaço ainda não passam pelo adb shell.
    [string]$Files = "",
    [switch]$Throttle,
    [string]$Dest = "",
    [string]$Device = "",
    # App a usar: com.anyconsole (Play) ou com.anyconsole.github.
    [string]$Package = "com.anyconsole",
    # Pacote de core (.zip, versão GitHub) pra instalar antes de rodar; com
    # -Core "runtime/<id>/<console>" roda esse core baixado.
    [string]$Install = "",
    # Save state no meio da corrida, como o menu do jogo faz (tira a Surface,
    # chama o core, devolve): "120:save,300:load".
    [string]$State = ""
)
$ErrorActionPreference = "Stop"
if (-not $Dest) { $Dest = Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "out" }
$adb = Join-Path $env:LOCALAPPDATA "Android\Sdk\platform-tools\adb.exe"
$pkg = $Package
$devArgs = if ($Device) { @("-s", $Device) } else { @() }

function Invoke-Adb { & $adb @devArgs @args; if ($LASTEXITCODE) { throw "adb $args falhou" } }

# Copia um arquivo do PC pra files/ do app (passando por /data/local/tmp).
function Send-ToApp([string]$local, [string]$remote) {
    $name = Split-Path $local -Leaf
    Invoke-Adb push $local "/data/local/tmp/$name" | Out-Null
    $dir = Split-Path $remote -Parent
    $target = "files/$($remote -replace '\\','/')"
    # rm antes do cp: arquivo somente leitura no PC chega somente leitura e o cp por cima é negado.
    Invoke-Adb shell "run-as $pkg mkdir -p files/$($dir -replace '\\','/') && run-as $pkg rm -f $target && run-as $pkg cp /data/local/tmp/$name $target && rm /data/local/tmp/$name"
}

$romName = Split-Path $Rom -Leaf
Send-ToApp $Rom "headless/roms/$romName"
$extra = @("-e", "rom", "headless/roms/$romName", "-e", "frames", "$Frames", "-e", "out", $Out)
if ($Files) {
    # Outros arquivos do jogo (trilhas de .cue, discos de .m3u), da mesma pasta da ROM.
    $names = @(foreach ($f in ($Files -split ",")) {
        $p = if (Split-Path $f -IsAbsolute) { $f } else { Join-Path (Split-Path $Rom -Parent) $f }
        $n = Split-Path $p -Leaf
        Send-ToApp $p "headless/roms/$n"
        $n
    })
    $extra += @("-e", "extra", "'$($names -join ',')'")
}
if ($Buttons) { $extra += @("-e", "input", $Buttons) }
if ($Dump) { $extra += @("-e", "dump", $Dump) }
if ($Core) { $extra += @("-e", "core", $Core) }
if ($Options) { $extra += @("-e", "options", "'$Options'") }
if ($Throttle) { $extra += @("-e", "throttle", "on") }
if ($State) { $extra += @("-e", "state", $State) }
if ($Install) {
    $zipName = Split-Path $Install -Leaf
    Send-ToApp $Install "headless/cores/$zipName"
    $extra += @("-e", "install", "headless/cores/$zipName")
}
if ($Ref) {
    $refName = Split-Path $Ref -Leaf
    Send-ToApp $Ref "headless/refs/$refName"
    $extra += @("-e", "ref", "headless/refs/$refName")
}

$result = & $adb @devArgs shell am instrument -w -r @extra "$pkg/com.anyconsole.shell.debug.HeadlessRunner" 2>&1
$result | Where-Object { $_ -match "INSTRUMENTATION_STATUS: stream=|^[a-z_]+=|INSTRUMENTATION_CODE|ERRO|TIMEOUT|core |tempo=|frames=|diferencas" } |
    ForEach-Object { $_ -replace "^INSTRUMENTATION_(STATUS|RESULT): stream=", "" }

# Baixa os PNGs e o resumo (cmd /c: o redirecionamento do PowerShell estraga binário).
$localDir = Join-Path $Dest $Out
New-Item -ItemType Directory -Force $localDir | Out-Null
# `$outFiles`, não `$files`: o PowerShell não diferencia maiúsculas e `$Files`
# (parâmetro [string]) juntaria a lista numa linha só.
$outFiles = (& $adb @devArgs shell "run-as $pkg ls -1 files/headless/$Out" 2>$null) -join "`n" -split "\s+"
foreach ($f in $outFiles) {
    $f = $f.Trim()
    if (-not $f) { continue }
    $target = Join-Path $localDir $f
    $serial = if ($Device) { "-s $Device " } else { "" }
    cmd /c "`"$adb`" $serial exec-out run-as $pkg cat files/headless/$Out/$f > `"$target`""
}
"saída: $localDir"
if (($result -join "`n") -match "INSTRUMENTATION_CODE: -1") { exit 0 } else { exit 1 }
