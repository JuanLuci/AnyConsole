package com.anyconsole.shell.library

import com.anyconsole.shell.CoreInfo

/** Qual core abre qual arquivo, pela extensão declarada em META_EXTENSIONS. */
object CoreMatch {

    private const val ANY = "*"

    fun extensionOf(fileName: String): String = fileName.substringAfterLast('.', "").lowercase()

    /** Extensões que mais de um console usa: só essas passam por [sniff]. */
    val AMBIGUOUS = setOf("exe", "iso", "pbp")

    /**
     * Console de um arquivo cuja extensão serve a mais de um console, pelo
     * conteúdo; [read] lê `n` bytes a partir de `offset` (null se não der).
     * O mesmo `catalog::sniff_with` do Windows:
     * - `.exe`: "PS-X EXE" é PlayStation, "MZ" é DOS;
     * - `.iso`: o identificador de sistema do volume ISO 9660 (byte 0x8008) é
     *   "PSP GAME" no PSP e "PLAYSTATION" no PS1;
     * - `.pbp` (EBOOT): o `DATA.PSAR` de um jogo de PS1 convertido começa com
     *   "PSISOIMG" ou "PSTITLEIMG"; sem isso é de PSP.
     * Outras extensões, ou conteúdo desconhecido, dão null.
     */
    fun sniff(fileName: String, read: (offset: Long, n: Int) -> ByteArray?): String? {
        fun ByteArray.text(n: Int) = if (size >= n) String(this, 0, n, Charsets.ISO_8859_1) else ""
        return when (extensionOf(fileName)) {
            "exe" -> {
                val h = read(0, 8) ?: return null
                when {
                    h.text(8) == "PS-X EXE" -> "ps1"
                    h.text(2) == "MZ" -> "dos"
                    else -> null
                }
            }
            "iso" -> {
                val id = read(0x8008, 11) ?: return null
                when {
                    id.text(8) == "PSP GAME" -> "psp"
                    id.text(11) == "PLAYSTATION" -> "ps1"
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
