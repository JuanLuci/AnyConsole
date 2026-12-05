# PCSX ReARMed (plugin libretro)

Plugin do AnyConsole pra PlayStation, usando o core libretro do
[PCSX ReARMed](https://github.com/libretro/pcsx_rearmed) através do
[`libretro-host`](../../libretro-host). Tem recompilador dinâmico pra ARM64.

## Licenças

- O código deste módulo (Kotlin, manifesto, script) é MIT, ver [LICENSE](LICENSE).
- O PCSX ReARMed é de seus autores, sob a **GNU General Public License 2.0**
  (ou posterior). O APK distribui o `libpcsx_rearmed_libretro.so` sem
  modificações, compilado de <https://github.com/libretro/pcsx_rearmed> no
  commit `921faa093e588c892d702b96419af2196f3d08dc` (fixado em
  `build-core.ps1`). Quem distribuir o APK precisa oferecer o código-fonte
  correspondente (esse endereço e commit) e manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do PCSX ReARMed.

## Compilar

```powershell
powershell -ExecutionPolicy Bypass -File cores\pcsx\build-core.ps1
```

```powershell
.\gradlew.bat :cores:pcsx:installDebug
```

O `.so` vai pra `src/main/jniLibs/arm64-v8a/` e não é versionado.

## BIOS

Sem BIOS o core usa a BIOS de alto nível (HLE) embutida, que roda boa parte
dos jogos e todo homebrew que testamos. O AnyConsole nunca distribui BIOS:
quem quiser a original (`scph5501.bin` e afins) coloca o arquivo extraído do
próprio console na pasta `system` do plugin.

## Formatos

`.cue` (com as trilhas), `.m3u` (jogos de vários discos), `.chd`, `.pbp`,
`.iso`, `.bin`/`.img` e executáveis `.exe`. No seletor, escolha o `.cue` (ou
o `.m3u`) junto com os arquivos que ele cita; o shell entrega cada um ao
core por `ICore.addFile` (API 3), e o adaptador põe todos na mesma pasta
virtual.

O PCSX abre o arquivo ele mesmo (`need_fullpath`), mas pede a interface de
arquivos do libretro (`GET_VFS_INTERFACE`, compilado com `USE_LIBRETRO_VFS`,
o padrão do `jni/Android.mk`). O adaptador entrega um caminho virtual com a
extensão certa (`cache/rom/<nome>`, que não existe no disco) e serve as
leituras direto do fd recebido do shell (`runtime/retro/src/vfs.rs`): nada é
copiado, e uma imagem de CD de centenas de MB carrega no mesmo tempo que um
`.exe`. No logcat aparece `ROM pela VFS, sem cópia`. BIOS e memory cards
continuam no disco, pela mesma VFS.

## Testado

Sem tela, pelo `HeadlessRunner` (ver [tools/headless](../../tools/headless)),
com exemplos do [PSn00bSDK](https://github.com/Lameguy64/PSn00bSDK) (MPL-2.0)
compilados por nós: `balls`, `billboard`, `gte` (cubo 3D com textura),
`n00bdemo` e `pads` (input conferido: A do ICore vira Cross). Imagem de CD:
`cdbrowse.bin` (exemplo `cdrom/cdbrowse`, `.bin` de uma trilha sem o `.cue`)
lista os arquivos do disco pela VFS, inclusive completado com zeros até 285 MB.
