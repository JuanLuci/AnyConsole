package com.anyconsole.shell.library

/**
 * Junta os arquivos que o usuário escolheu de uma vez em jogos.
 *
 * Um .m3u (lista de discos) ou um .cue/.gdi/.ccd (folha de trilhas) aponta
 * pra outros arquivos pelo nome; o jogo é ele, e os arquivos que ele cita
 * vão junto como extras (ICore.addFile). Um .m3u leva também os .cue que
 * cita e as trilhas desses .cue. Arquivo que nenhuma folha cita vira um jogo
 * sozinho, como antes.
 *
 * Só nomes: quem lê o conteúdo das folhas é quem chama ([read]).
 */
object GameFiles {

    /** Extensões que apontam pra outros arquivos, da mais "de fora" pra dentro. */
    val SHEETS = listOf("m3u", "cue", "gdi", "ccd", "toc")

    /** Um jogo: o arquivo principal e os outros que ele usa. */
    data class Group<T>(val main: T, val extras: List<T>, val missing: List<String>)

    /**
     * [files]: os escolhidos; [name] dá o nome de cada um; [read] o texto de
     * uma folha (null se não der pra ler).
     */
    fun <T> group(files: List<T>, name: (T) -> String, read: (T) -> String?): List<Group<T>> {
        val byName = files.associateBy { name(it).lowercase() }
        val refs = HashMap<T, List<String>>()
        for (f in files) {
            if (CoreMatch.extensionOf(name(f)) in SHEETS) refs[f] = read(f)?.let { references(name(f), it) } ?: emptyList()
        }
        // Tudo que alguma folha cita, direta ou indiretamente (m3u -> cue -> bin).
        fun closure(sheet: T): Pair<List<T>, List<String>> {
            val found = LinkedHashSet<T>()
            val missing = ArrayList<String>()
            val queue = ArrayDeque(refs[sheet].orEmpty())
            while (queue.isNotEmpty()) {
                val ref = queue.removeFirst()
                val f = byName[ref.lowercase()]
                if (f == null) {
                    // O .sub do CloneCD é opcional.
                    if (ref !in missing && !ref.endsWith(".sub", ignoreCase = true)) missing += ref
                } else if (f != sheet && found.add(f)) {
                    queue.addAll(refs[f].orEmpty())
                }
            }
            return found.toList() to missing
        }

        val cited = HashSet<T>()
        val groups = ArrayList<Group<T>>()
        // Folhas de fora primeiro: um .m3u engole os .cue dele.
        val sheets = files.filter { it in refs }.sortedBy { SHEETS.indexOf(CoreMatch.extensionOf(name(it))) }
        for (s in sheets) {
            if (s in cited) continue
            val (extras, missing) = closure(s)
            cited += extras
            groups += Group(s, extras, missing)
        }
        for (f in files) {
            if (f !in refs && f !in cited) groups += Group(f, emptyList(), emptyList())
        }
        return groups
    }

    /** Nomes de arquivo citados por uma folha (sem pastas, sem repetir). */
    fun references(sheetName: String, text: String): List<String> {
        val ext = CoreMatch.extensionOf(sheetName)
        val names = when (ext) {
            "m3u" -> text.lineSequence().map { it.trim() }.filter { it.isNotEmpty() && !it.startsWith("#") }.toList()
            "cue" -> CUE_FILE.findAll(text).map { m -> m.groupValues[1].ifEmpty { m.groupValues[2] } }.toList()
            // GDI: "1 0 4 2352 track01.bin 0" ou com o nome entre aspas.
            "gdi" -> text.lineSequence().drop(1).mapNotNull { line ->
                GDI_QUOTED.find(line)?.groupValues?.get(1) ?: line.trim().split(Regex("\\s+")).getOrNull(4)
            }.toList()
            // CloneCD: o .ccd usa o .img e o .sub de mesmo nome.
            "ccd" -> sheetName.substringBeforeLast('.').let { listOf("$it.img", "$it.sub") }
            else -> emptyList()
        }
        return names.map { it.substringAfterLast('/').substringAfterLast('\\') }.filter { it.isNotEmpty() }.distinct()
    }

    private val CUE_FILE = Regex("""(?im)^\s*FILE\s+(?:"([^"]+)"|(\S+))""")
    private val GDI_QUOTED = Regex(""""([^"]+)"""")
}
