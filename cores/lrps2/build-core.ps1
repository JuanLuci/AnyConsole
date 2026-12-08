# SPDX-License-Identifier: MIT
# Builds the LRPS2 libretro core for arm64-v8a from source
# (https://github.com/libretro/ps2, commit pinned below) and copies it into the
# plugin's jniLibs. Same recipe as the libretro buildbot. It is a big build: it
# runs on GitHub CI (.github/workflows/android.yml), not on the PC.
#
#   pwsh -File cores/lrps2/build-core.ps1 -Jobs 4
param(
    [string]$Commit = "528014fc3fc4e462856777ba9ea2aa033cf82abc",
    [int]$Jobs = 1,
    [string]$Deps = ""
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

# Our own fixes on top of the pinned commit, applied before the build
# (source-core.ps1 goes back to the same commit without touching them). They
# live in here so the CI cache, keyed by this script's hash, rebuilds when they change.
#
# State loaded right when the game opens (the shell's "continue"): the core
# recovers the game's CRC but not the serial, which only the boot reads from
# SYSTEM.CNF, and the game runs without the GameDB fixes (in Black: VU clamping
# against the spiky polygons and the collision patch).
$patches = @(@'
diff --git a/pcsx2/VMManager.c b/pcsx2/VMManager.c
index 2215543..99d5a78 100644
--- a/pcsx2/VMManager.c
+++ b/pcsx2/VMManager.c
@@ -356,9 +356,26 @@ static void ApplyGameFixes(void)
 
 void vm_refresh_running_game_after_state_load(void)
 {
+	/* A state loaded before the BIOS reached the disc (one loaded right
+	 * after the game opens) restores the game's ElfCRC but not its
+	 * serial, which only the boot path reads from SYSTEM.CNF: without it
+	 * the GameDB entry, its fixes and its patches are never applied.
+	 * Read the serial from the disc, keeping the ELF the state ran. */
+	if (!DiscSerial[0] && ElfCRC)
+	{
+		static char elf[PCSX2_PATH_MAX];
+		const u32 crc   = ElfCRC;
+		const u32 entry = ElfEntry;
+		strlcpy(elf, LastELF, sizeof(elf));
+		cdvdReloadElfInfo(NULL);
+		ElfCRC   = crc;
+		ElfEntry = entry;
+		strlcpy(LastELF, elf, PCSX2_PATH_MAX);
+	}
+
 	/* The state restored ElfCRC, g_GameStarted and g_GameLoading;
-	 * UpdateRunningGame re-derives the serial from the disc and the CRC
-	 * from them, and returns early when nothing changed. */
+	 * UpdateRunningGame derives the serial and the CRC from them, and
+	 * returns early when nothing changed. */
 	UpdateRunningGame(false, false, false);
 }
 
'@)

if (-not $Deps) { $Deps = Join-Path $here "../../../AnyConsole-deps" }
$src = Join-Path $Deps "lrps2"
if (-not (Test-Path (Join-Path $src ".git"))) {
    New-Item -ItemType Directory -Force $Deps | Out-Null
    git clone --filter=blob:none https://github.com/libretro/ps2.git $src
    if ($LASTEXITCODE) { throw "clone do LRPS2 falhou" }
}
git -C $src fetch origin $Commit
git -C $src checkout --detach --force $Commit
if ($LASTEXITCODE) { throw "checkout de $Commit falhou" }
git -C $src reset --hard --quiet $Commit
foreach ($p in $patches) {
    $file = Join-Path ([IO.Path]::GetTempPath()) "lrps2-$([guid]::NewGuid()).patch"
    [IO.File]::WriteAllText($file, ($p -replace "`r`n", "`n") + "`n", [Text.UTF8Encoding]::new($false))
    git -C $src apply --whitespace=nowarn $file
    $ok = -not $LASTEXITCODE
    Remove-Item $file
    if (-not $ok) { throw "patch do LRPS2 não aplicou" }
}

& (Join-Path $here "../source-core.ps1") -Name lrps2 -Repo https://github.com/libretro/ps2.git -Commit $Commit `
    -Module $here -Library libpcsx2_libretro.so -Jobs $Jobs -Deps $Deps `
    -CMakeArgs "-DCMAKE_POLICY_VERSION_MINIMUM=3.18" -Target pcsx2_libretro -Output bin/pcsx2_libretro.so
