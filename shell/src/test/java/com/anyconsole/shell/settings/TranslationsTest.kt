package com.anyconsole.shell.settings

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element
import java.io.File
import java.util.Locale
import javax.xml.parsers.DocumentBuilderFactory

/** Every language has every text, with the same placeholders, so a missing translation fails here. */
class TranslationsTest {

    // Unit tests run from the module's folder.
    private val res = File("src/main/res")

    /** The translated folders: values-pt-rBR, and any added later. */
    private val translated = res.listFiles().orEmpty()
        .filter { it.isDirectory && it.name.startsWith("values-") && languageTag(it.name) != null }
        .sortedBy { it.name }

    @Test
    fun everyLanguageHasTheSameTextsAndPlaceholders() {
        val base = texts(File(res, "values"))
        assertTrue(base.size > 100)
        assertTrue(translated.isNotEmpty())
        for (folder in translated) {
            val other = texts(folder)
            assertEquals("missing in ${folder.name}", emptySet<String>(), base.keys - other.keys)
            assertEquals("only in ${folder.name}", emptySet<String>(), other.keys - base.keys)
            for ((key, placeholders) in base) {
                assertEquals("${folder.name}: $key", placeholders, other.getValue(key))
            }
        }
    }

    @Test
    fun theLanguageListMatchesTheFolders() {
        // The default folder is the first language, as resources.properties says for localeConfig.
        val props = File(res, "resources.properties").readLines().map { it.trim() }
        assertTrue(props.contains("unqualifiedResLocale=${AppLanguage.TAGS.first()}"))
        assertEquals(AppLanguage.TAGS.drop(1).sorted(), translated.mapNotNull { languageTag(it.name) }.sorted())
    }

    @Test
    fun placeholdersAreFound() {
        assertEquals(listOf("%1\$s", "%2\$d"), placeholders("Copy %2\$d of %1\$s, 100%% done"))
        assertEquals(listOf("%d", "%s"), placeholders("%s and %d"))
    }

    /** "values-pt-rBR" → "pt-BR"; null for folders that aren't a language (values-night, values-v31). */
    private fun languageTag(folder: String): String? {
        val q = folder.removePrefix("values-")
        val m = Regex("([a-z]{2,3})(?:-r([A-Z]{2}))?").matchEntire(q) ?: return null
        val locale = Locale.Builder().setLanguage(m.groupValues[1]).setRegion(m.groupValues[2]).build()
        return locale.toLanguageTag()
    }

    /** "string:name" or "plurals:name" → its placeholders; texts that aren't translated are left out. */
    private fun texts(folder: File): Map<String, List<String>> {
        val out = HashMap<String, List<String>>()
        val files = folder.listFiles { f -> f.name.endsWith(".xml") }.orEmpty()
        for (file in files) {
            val doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(file)
            val nodes = doc.documentElement.childNodes
            for (i in 0 until nodes.length) {
                val e = nodes.item(i) as? Element ?: continue
                if (e.tagName != "string" && e.tagName != "plurals") continue
                if (e.getAttribute("translatable") == "false") continue
                val found = placeholders(e.textContent)
                // A plural's "one" may leave the number out: what counts is the set across its items.
                out["${e.tagName}:${e.getAttribute("name")}"] = if (e.tagName == "plurals") found.distinct() else found
            }
        }
        return out
    }

    private fun placeholders(text: String): List<String> =
        PLACEHOLDER.findAll(text.replace("%%", "")).map { it.value }.sorted().toList()

    private companion object {
        val PLACEHOLDER = Regex("%(\\d+\\$)?[-#+ 0,(]*\\d*(\\.\\d+)?[sdfxXc]")
    }
}
