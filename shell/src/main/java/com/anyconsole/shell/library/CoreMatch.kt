package com.anyconsole.shell.library

import com.anyconsole.shell.CoreInfo

/** Qual core abre qual arquivo, pela extensão declarada em META_EXTENSIONS. */
object CoreMatch {

    private const val ANY = "*"

    fun extensionOf(fileName: String): String = fileName.substringAfterLast('.', "").lowercase()

    /** Extensões que mais de um console usa: só essas passam por [sniff]. */
    val AMBIGUOUS = setOf("exe", "iso", "pbp", "elf", "zip", "cue")

    private fun ByteArray.text(n: Int) = if (size >= n) String(this, 0, n, Charsets.ISO_8859_1) else ""
    private fun ByteArray.u16le(i: Int) = (this[i].toInt() and 0xff) or ((this[i + 1].toInt() and 0xff) shl 8)
    private fun ByteArray.u32le(i: Int) = (u16le(i).toLong()) or (u16le(i + 2).toLong() shl 16)

    /**
     * Console de um arquivo cuja extensão serve a mais de um console, pelo
     * conteúdo; [read] lê `n` bytes a partir de `offset` (null se não der).
     * O mesmo `catalog::sniff_with` do Windows:
     * - `.exe`: "PS-X EXE" é PlayStation, "MZ" é DOS;
     * - `.iso`: número mágico do GameCube/Wii no cabeçalho; senão o
     *   identificador de sistema do volume ISO 9660 (byte 0x8008), "PSP GAME"
     *   no PSP e "PLAYSTATION" no PS1 e no PS2 (o do PS2 tem "BOOT2" no
     *   SYSTEM.CNF);
     * - `.pbp` (EBOOT): o `DATA.PSAR` de um jogo de PS1 convertido começa com
     *   "PSISOIMG" ou "PSTITLEIMG"; sem isso é de PSP;
     * - `.elf`: PowerPC é GameCube; MIPS é PS2 se o e_flags diz R5900 (o
     *   EE), senão PSP;
     * - `.zip`: com .exe/.com/.bat é DOS; só chips é romset de arcade.
     *
     * Só no Android:
     * - `.cue`: o tipo da primeira faixa. Disco de PS1 é todo MODE2 (XA), o
     *   de Saturn começa pela faixa de dados MODE1 e o de PC Engine CD por
     *   uma faixa de áudio (o aviso de "use num CD-ROM²"). O Windows lê a
     *   trilha de dados (`catalog::cue_console`); aqui a folha chega por URI,
     *   sem acesso à trilha.
     *
     * Outras extensões, ou conteúdo desconhecido, dão null.
     */
    fun sniff(fileName: String, read: (offset: Long, n: Int) -> ByteArray?): String? {
        return when (extensionOf(fileName)) {
            "cue" -> {
                val track = CUE_TRACK.find(readText(read, MAX_CUE))?.groupValues?.get(1)?.uppercase() ?: return null
                when {
                    track.startsWith("MODE2") -> "ps1"
                    track.startsWith("MODE1") -> "saturn"
                    track == "AUDIO" -> "pce"
                    else -> null
                }
            }
            "elf" -> {
                val h = read(0, 0x28) ?: return null
                if (h.text(4) != "\u007fELF") return null
                val machine = if (h[5].toInt() == 2) {
                    ((h[0x12].toInt() and 0xff) shl 8) or (h[0x13].toInt() and 0xff)
                } else {
                    h.u16le(0x12)
                }
                when (machine) {
                    0x14 -> "gc"
                    // e_flags: máquina 0x92 é o R5900 do PS2; o Allegrex do PSP é 0xA2.
                    8 -> if (h[5].toInt() != 2 && (h[0x26].toInt() and 0xff) == 0x92) "ps2" else "psp"
                    else -> null
                }
            }
            "zip" -> zipConsole(read)
            "exe" -> {
                val h = read(0, 8) ?: return null
                when {
                    h.text(8) == "PS-X EXE" -> "ps1"
                    h.text(2) == "MZ" -> "dos"
                    else -> null
                }
            }
            "iso" -> {
                segaDisc(read)?.let { return it }
                // Disco de GameCube/Wii não é ISO 9660: número mágico no cabeçalho.
                read(0x18, 8)?.let { h ->
                    if (h.u32le(4) == 0x3D9F33C2L) return "gc"
                    if (h.u32le(0) == 0xA39E1C5DL) return "wii"
                }
                val id = read(0x8008, 11) ?: return null
                when {
                    id.text(8) == "PSP GAME" -> "psp"
                    id.text(11) == "PLAYSTATION" -> playstation(read)
                    else -> null
                }
            }
            "pbp" -> {
                val h = read(0, 0x28) ?: return null
                if (h.text(4) != "\u0000PBP") return null
                val psar = (h[0x24].toLong() and 0xff) or ((h[0x25].toLong() and 0xff) shl 8) or
                    ((h[0x26].toLong() and 0xff) shl 16) or ((h[0x27].toLong() and 0xff) shl 24)
                val d = read(psar, 10)
                if (d != null && (d.text(8) == "PSISOIMG" || d.text(10) == "PSTITLEIMG")) "ps1" else "psp"
            }
            else -> null
        }
    }

    /** PS1 ou PS2 num volume que já se sabe ser de PlayStation: o do PS2 tem "BOOT2" no SYSTEM.CNF. */
    private fun playstation(read: (Long, Int) -> ByteArray?): String {
        val cnf = isoFile(read, "SYSTEM.CNF")
        return if (cnf != null && "BOOT2" in String(cnf, Charsets.ISO_8859_1)) "ps2" else "ps1"
    }

    /** Mega CD e Saturn: o setor 0 do disco começa com o nome do sistema. */
    private fun segaDisc(read: (Long, Int) -> ByteArray?): String? {
        val h = read(0, 16) ?: return null
        return when {
            h.text(14) == "SEGADISCSYSTEM" -> "segacd"
            h.text(15) == "SEGA SEGASATURN" -> "saturn"
            else -> null
        }
    }

    /**
     * Console de um disco pelo conteúdo da primeira trilha de dados de um
     * `.cue`. [sheet] é o texto da folha; [openTrack] abre um arquivo citado
     * nela, pelo nome (null se não tiver). [read] de [discConsole] vê os
     * setores de 2048 bytes da trilha, sem o cabeçalho dos setores brutos:
     * - setor 0 com "SEGADISCSYSTEM" é Mega CD; com "SEGA SEGASATURN", Saturn;
     * - setor 0 com "PC-FX:Hu_CD-ROM" é PC-FX;
     * - setor 1 com "PC Engine CD-ROM SYSTEM" em 0x20 é PC Engine CD;
     * - volume ISO 9660 "PLAYSTATION" é PS1 ou PS2;
     * - volume com IPL.TXT na raiz é Neo Geo CD.
     * Null se a folha não tem trilha de dados ou se não deu pra ler.
     */
    fun sniffCueData(sheet: String, openTrack: (String) -> ((Long, Int) -> ByteArray?)?): String? {
        val track = cueDataTrack(sheet) ?: return null
        val raw = openTrack(track.file) ?: return null
        return discConsole(cooked(raw, track.mode, track.start))
    }

    private fun discConsole(read: (Long, Int) -> ByteArray?): String? {
        segaDisc(read)?.let { return it }
        val s0 = read(0, 32) ?: return null
        if (s0.text(15) == "PC-FX:Hu_CD-ROM") return "pcfx"
        if (read(2048 + 0x20, 23)?.text(23) == "PC Engine CD-ROM SYSTEM") return "pce"
        if (read(0x8008, 11)?.text(11) == "PLAYSTATION") return playstation(read)
        if (isoFile(read, "IPL.TXT") != null) return "neocd"
        return null
    }

    /** A trilha de dados de uma folha: arquivo, modo (ex.: "MODE1/2352") e onde começa no arquivo, em setores. */
    private data class CueTrack(val file: String, val mode: String, val start: Long)

    private fun cueDataTrack(sheet: String): CueTrack? {
        var file: String? = null
        var mode: String? = null
        for (line in sheet.lineSequence()) {
            val t = line.trim()
            val word = t.substringBefore(' ').uppercase()
            val rest = t.substringAfter(' ', "").trim()
            when (word) {
                "FILE" -> {
                    file = if (rest.startsWith('"')) rest.drop(1).substringBefore('"') else rest.substringBeforeLast(' ')
                    mode = null
                }
                "TRACK" -> mode = rest.split(WHITESPACE).getOrNull(1)?.uppercase()?.takeIf { it.startsWith("MODE") }
                "INDEX" -> {
                    val parts = rest.split(WHITESPACE)
                    val f = file
                    val m = mode
                    if (f != null && m != null && parts.getOrNull(0)?.toIntOrNull() == 1) {
                        val msf = parts.getOrNull(1)?.split(':')?.mapNotNull { it.toLongOrNull() }
                        if (msf == null || msf.size != 3) return null
                        return CueTrack(f, m, (msf[0] * 60 + msf[1]) * 75 + msf[2])
                    }
                }
            }
        }
        return null
    }

    private val WHITESPACE = Regex("""\s+""")

    /**
     * Os dados de 2048 bytes por setor de uma trilha, a partir do setor
     * [start] do arquivo. Setor bruto de 2352 bytes tem 16 bytes de cabeçalho
     * no MODE1 e 24 no MODE2 (XA); 2336 é MODE2 sem a sincronia.
     */
    private fun cooked(raw: (Long, Int) -> ByteArray?, mode: String, start: Long): (Long, Int) -> ByteArray? {
        val size = mode.substringAfter('/', "2048").toIntOrNull() ?: 2048
        val header = when {
            size == 2048 -> 0
            size == 2336 -> 8
            mode.startsWith("MODE1") -> 16
            else -> 24
        }
        return { offset, n ->
            val out = ByteArray(n)
            var done = 0
            var ok = true
            while (ok && done < n) {
                val pos = offset + done
                val within = (pos % 2048).toInt()
                val take = minOf(2048 - within, n - done)
                val chunk = raw((start + pos / 2048) * size + header + within, take)
                if (chunk == null || chunk.size < take) ok = false else System.arraycopy(chunk, 0, out, done, take)
                done += take
            }
            if (ok) out else null
        }
    }

    private const val MAX_CUE = 16 * 1024
    private val CUE_TRACK = Regex("""(?im)^\s*TRACK\s+\d+\s+(\S+)""")

    /**
     * Começo de um arquivo de texto, até [max] bytes. [read] só devolve
     * pedaços inteiros, então no fim do arquivo os pedaços vão diminuindo.
     */
    private fun readText(read: (Long, Int) -> ByteArray?, max: Int): String {
        val out = StringBuilder()
        var off = 0L
        var step = 512
        while (step > 0 && off < max) {
            val chunk = read(off, step)
            if (chunk == null) {
                step /= 2
                continue
            }
            out.append(String(chunk, Charsets.ISO_8859_1))
            off += chunk.size
        }
        return out.toString()
    }

    /** Arquivo na raiz de um volume ISO 9660 (até 4 KB), pelo nome sem a versão (";1"). */
    private fun isoFile(read: (Long, Int) -> ByteArray?, name: String): ByteArray? {
        val sector = 2048L
        val root = read(16 * sector + 156, 34) ?: return null
        val lba = root.u32le(2)
        val len = minOf(root.u32le(10), 8 * sector).toInt()
        val dir = read(lba * sector, len) ?: return null
        var i = 0
        while (i + 33 < dir.size) {
            val rec = dir[i].toInt() and 0xff
            if (rec == 0) {
                // Registros não cruzam setor: pula pro próximo.
                i = (i / sector.toInt() + 1) * sector.toInt()
                continue
            }
            val n = dir[i + 32].toInt() and 0xff
            if (i + 33 + n > dir.size) return null
            val id = String(dir, i + 33, n, Charsets.ISO_8859_1).substringBefore(';')
            if (id.equals(name, ignoreCase = true)) {
                val size = minOf(dir.u32le(i + 10), 4096L).toInt()
                return read(dir.u32le(i + 2) * sector, size)
            }
            i += rec
        }
        return null
    }

    /**
     * Zip de DOS (tem .exe/.com/.bat) ou romset de arcade (só chips). Percorre
     * os cabeçalhos locais; com tamanhos no descritor de dados (bit 3), desiste.
     */
    private fun zipConsole(read: (Long, Int) -> ByteArray?): String? {
        var off = 0L
        repeat(256) {
            val h = read(off, 30) ?: return null
            if (h.text(4) != "PK\u0003\u0004") {
                // Fim dos arquivos (diretório central): nenhum executável de DOS.
                return if (off > 0 && h.text(4) == "PK\u0001\u0002") "arcade" else null
            }
            val flags = h.u16le(6)
            val size = h.u32le(18)
            val nameLen = h.u16le(26)
            val extra = h.u16le(28)
            val name = read(off + 30, nameLen)?.let { String(it, Charsets.ISO_8859_1).lowercase() } ?: return null
            if (name.endsWith(".exe") || name.endsWith(".com") || name.endsWith(".bat")) return "dos"
            if (flags and 8 != 0) return null
            off += 30 + nameLen + extra + size
        }
        return null
    }

    /**
     * Cores que abrem o arquivo. Os que declaram a extensão vêm antes e, se
     * houver algum, os genéricos ("*") ficam de fora. Com [console] (o
     * resultado de [sniff]), só os cores daquele console.
     */
    fun candidates(fileName: String, cores: List<CoreInfo>, console: String? = null): List<CoreInfo> {
        val ext = extensionOf(fileName)
        val exact = if (ext.isEmpty()) {
            emptyList()
        } else {
            cores.filter { ext in it.extensions && (console == null || it.console == console) }
        }
        return exact.ifEmpty { cores.filter { ANY in it.extensions } }
    }

    /**
     * Core pra abrir [game] agora. Fica com o core gravado enquanto ele for
     * uma boa escolha. Se ele foi desinstalado, ou se era um genérico e agora
     * existe um core específico pra extensão, troca pelo melhor candidato.
     */
    fun resolve(game: Game, cores: List<CoreInfo>): CoreInfo? {
        val candidates = candidates(game.fileName, cores)
        return candidates.firstOrNull { it.id == game.coreId } ?: candidates.firstOrNull()
    }
}
