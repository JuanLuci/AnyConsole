package com.anyconsole.shell.library

/**
 * Groups the files the user picked at once into games.
 *
 * A .m3u (disc list) or a .cue/.gdi/.ccd (track sheet) points
 * to other files by name; the game is the sheet, and the files it lists
 * go along as extras (ICore.addFile). A .m3u also takes the .cue files it
 * lists and those .cue files' tracks. A file no sheet lists becomes a game
 * on its own, as before.
 *
 * Names only: the caller reads the sheets' content ([read]).
 */
object GameFiles {

    /** Extensions that point to other files, from the outermost inward. */
    val SHEETS = listOf("m3u", "cue", "gdi", "ccd", "toc")

    /** A game: the main file and the others it uses. */
    data class Group<T>(val main: T, val extras: List<T>, val missing: List<String>)

    /**
     * [files]: the picked ones; [name] gives each one's name; [read] the text of
     * a sheet (null if it can't be read).
     */
    fun <T> group(files: List<T>, name: (T) -> String, read: (T) -> String?): List<Group<T>> {
        val byName = files.associateBy { name(it).lowercase() }
        val refs = HashMap<T, List<String>>()
        for (f in files) {
            if (CoreMatch.extensionOf(name(f)) in SHEETS) refs[f] = read(f)?.let { references(name(f), it) } ?: emptyList()
        }
        // Everything some sheet lists, directly or indirectly (m3u -> cue -> bin).
        fun closure(sheet: T): Pair<List<T>, List<String>> {
            val found = LinkedHashSet<T>()
            val missing = ArrayList<String>()
            val queue = ArrayDeque(refs[sheet].orEmpty())
            while (queue.isNotEmpty()) {
                val ref = queue.removeFirst()
                val f = byName[ref.lowercase()]
                if (f == null) {
                    // The CloneCD .sub is optional.
                    if (ref !in missing && !ref.endsWith(".sub", ignoreCase = true)) missing += ref
                } else if (f != sheet && found.add(f)) {
                    queue.addAll(refs[f].orEmpty())
                }
            }
            return found.toList() to missing
        }

        val cited = HashSet<T>()
        val groups = ArrayList<Group<T>>()
        // Outer sheets first: a .m3u swallows its .cue files.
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

    /** File names listed by a sheet (no folders, no duplicates). */
    fun references(sheetName: String, text: String): List<String> {
        val ext = CoreMatch.extensionOf(sheetName)
        val names = when (ext) {
            "m3u" -> text.lineSequence().map { it.trim() }.filter { it.isNotEmpty() && !it.startsWith("#") }.toList()
            "cue" -> CUE_FILE.findAll(text).map { m -> m.groupValues[1].ifEmpty { m.groupValues[2] } }.toList()
            // GDI: "1 0 4 2352 track01.bin 0" or with the name in quotes.
            "gdi" -> text.lineSequence().drop(1).mapNotNull { line ->
                GDI_QUOTED.find(line)?.groupValues?.get(1) ?: line.trim().split(Regex("\\s+")).getOrNull(4)
            }.toList()
            // CloneCD: the .ccd uses the .img and the .sub with the same name.
            "ccd" -> sheetName.substringBeforeLast('.').let { listOf("$it.img", "$it.sub") }
            else -> emptyList()
        }
        return names.map { it.substringAfterLast('/').substringAfterLast('\\') }.filter { it.isNotEmpty() }.distinct()
    }

    private val CUE_FILE = Regex("""(?im)^\s*FILE\s+(?:"([^"]+)"|(\S+))""")
    private val GDI_QUOTED = Regex(""""([^"]+)"""")
}
