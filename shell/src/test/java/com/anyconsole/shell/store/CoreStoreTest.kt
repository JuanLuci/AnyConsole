package com.anyconsole.shell.store

import com.anyconsole.core.pkg.CoreManifest
import com.anyconsole.core.pkg.CorePackage
import com.anyconsole.core.pkg.PackageRejected
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.io.IOException
import java.security.MessageDigest
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

class CoreStoreTest {

    @get:Rule
    val tmp = TemporaryFolder()

    private val dolphin = CoreManifest(
        id = "dolphin",
        name = "Dolphin",
        version = "1.0",
        library = "libdolphin_libretro.so",
        services = listOf(
            CoreManifest.Service("gc", listOf("iso", "rvz")),
            CoreManifest.Service("wii", listOf("iso", "wbfs")),
        ),
        options = mapOf("a" to "1"),
        env = mapOf("EXTERNAL_STORAGE" to "\$saves"),
        systemAssets = true,
    )

    private fun zip(name: String, entries: Map<String, String>): File {
        val f = tmp.newFile(name)
        ZipOutputStream(f.outputStream()).use { z ->
            for ((path, text) in entries) {
                z.putNextEntry(ZipEntry(path))
                z.write(text.toByteArray())
                z.closeEntry()
            }
        }
        return f
    }

    private fun pkg(m: CoreManifest, lib: String = "elf", name: String = "${m.id}.zip") = zip(
        name,
        mapOf(
            "core.json" to m.toJson().toString(),
            "lib/${m.library}" to lib,
            "system/dolphin-emu/Sys/x.txt" to "sys",
        ),
    )

    private fun sha(f: File) = MessageDigest.getInstance("SHA-256").digest(f.readBytes()).joinToString("") { "%02x".format(it) }

    @Test
    fun manifestRoundTripsAndRejectsUnsafeNames() {
        assertEquals(dolphin, CoreManifest.parse(dolphin.toJson().toString()))
        for (bad in listOf(dolphin.copy(id = "../x"), dolphin.copy(library = "../../libx.so"), dolphin.copy(library = "x.so"))) {
            try {
                CoreManifest.parse(bad.toJson().toString())
                fail("aceitou $bad")
            } catch (e: IllegalArgumentException) {
                // expected
            }
        }
    }

    @Test
    fun installsListsAndReplaces() {
        val cores = tmp.newFolder("cores")
        CorePackage.install(pkg(dolphin), cores)
        assertEquals("elf", File(cores, "dolphin/lib/libdolphin_libretro.so").readText())
        assertTrue(File(cores, "dolphin/system/dolphin-emu/Sys/x.txt").isFile)
        assertEquals(listOf(dolphin), CorePackage.installed(cores))

        // A new version replaces the whole folder and leaves no leftovers.
        CorePackage.install(pkg(dolphin.copy(version = "2.0"), lib = "elf2", name = "v2.zip"), cores)
        assertEquals("2.0", CorePackage.installed(cores).single().version)
        assertEquals("elf2", File(cores, "dolphin/lib/libdolphin_libretro.so").readText())
        assertEquals(listOf("dolphin"), cores.list()!!.toList())

        CorePackage.remove(cores, "dolphin")
        assertEquals(emptyList<CoreManifest>(), CorePackage.installed(cores))
    }

    @Test
    fun brokenPackageKeepsTheInstalledCore() {
        val cores = tmp.newFolder("cores")
        CorePackage.install(pkg(dolphin), cores)
        val noLib = zip("nolib.zip", mapOf("core.json" to dolphin.copy(version = "3").toJson().toString()))
        val escape = zip("escape.zip", mapOf("core.json" to dolphin.toJson().toString(), "lib/../../evil.so" to "x"))
        val other = zip("other.zip", mapOf("core.json" to dolphin.toJson().toString(), "evil.sh" to "x"))
        for (bad in listOf(noLib, escape, other)) {
            try {
                CorePackage.install(bad, cores)
                fail("aceitou ${bad.name}")
            } catch (e: IOException) {
                // expected
            }
        }
        assertEquals("1.0", CorePackage.installed(cores).single().version)
        assertFalse(File(tmp.root, "evil.so").exists())
        assertEquals(listOf("dolphin"), cores.list()!!.toList())
    }

    @Test
    fun aRefusedPackageSaysWhy() {
        val cores = tmp.newFolder("cores")
        fun reason(f: File): PackageRejected.Reason? = try {
            CorePackage.install(f, cores)
            null
        } catch (e: PackageRejected) {
            e.reason
        }
        val newer = dolphin.toJson().put("format", CoreManifest.FORMAT + 1).toString()
        assertEquals(PackageRejected.Reason.NEWER_APP, reason(zip("newer.zip", mapOf("core.json" to newer, "lib/${dolphin.library}" to "elf"))))
        assertEquals(PackageRejected.Reason.DAMAGED, reason(zip("nolib.zip", mapOf("core.json" to dolphin.toJson().toString()))))
        assertEquals(PackageRejected.Reason.DAMAGED, reason(zip("nomanifest.zip", mapOf("lib/${dolphin.library}" to "elf"))))
        assertEquals(PackageRejected.Reason.DAMAGED, reason(zip("badjson.zip", mapOf("core.json" to "{", "lib/${dolphin.library}" to "elf"))))
        assertEquals(PackageRejected.Reason.DAMAGED, reason(zip("badid.zip", mapOf("core.json" to dolphin.copy(id = "../x").toJson().toString()))))
        assertEquals(emptyList<CoreManifest>(), CorePackage.installed(cores))
    }

    @Test
    fun safeNames() {
        assertTrue(CorePackage.safeName("lib/libx.so"))
        assertTrue(CorePackage.safeName("system/PPSSPP/font.pgf"))
        assertFalse(CorePackage.safeName("/lib/x"))
        assertFalse(CorePackage.safeName("lib\\x"))
        assertFalse(CorePackage.safeName("system/../x"))
        assertFalse(CorePackage.safeName("AndroidManifest.xml"))
        assertFalse(CorePackage.safeName("C:/x"))
    }

    @Test
    fun brokenInstallIsNotListed() {
        val cores = tmp.newFolder("cores")
        File(cores, "x").mkdirs()
        File(cores, "x/core.json").writeText(dolphin.copy(id = "x").toJson().toString())
        // Without the lib: doesn't show up.
        assertNull(CorePackage.read(File(cores, "x")))
        assertEquals(emptyList<CoreManifest>(), CorePackage.installed(cores))
    }

    @Test
    fun catalogParsesAndResolvesNextToIt() {
        val c = CoreCatalog.parse(
            """{"cores":[
                {"id":"mgba","name":"mGBA","version":"1","file":"mgba.zip","sha256":"${"a".repeat(64)}","size":10,"consoles":["gba","gb"]},
                {"id":"bad","file":"../x.zip","sha256":"${"a".repeat(64)}"},
                {"id":"bad2","file":"x.zip","sha256":"nope"}
            ]}""",
        )
        assertEquals(listOf("mgba"), c.cores.map { it.id })
        assertEquals(listOf("gba", "gb"), c.cores[0].consoles)
        assertEquals(
            "https://x.test/releases/download/cores/mgba.zip",
            CoreCatalog.resolve("https://x.test/releases/download/cores/catalog.json", "mgba.zip"),
        )
    }

    @Test
    fun downloadChecksTheHash() {
        val src = pkg(dolphin)
        val out = File(tmp.root, "baixado.zip")
        var last = 0L
        CoreStore.downloadTo(src.toURI().toString(), out, sha(src), src.length()) { done, _ -> last = done }
        assertEquals(src.length(), last)
        assertEquals(sha(src), sha(out))
        try {
            CoreStore.downloadTo(src.toURI().toString(), out, "0".repeat(64), -1) { _, _ -> }
            fail("accepted a wrong hash")
        } catch (e: CoreStore.ChecksumMismatch) {
            assertFalse(out.exists())
        }
    }

    @Test
    fun runtimeCoresBecomeOneCoreInfoPerConsole() {
        val infos = CoreStore.infos("com.anyconsole.github", dolphin)
        assertEquals(listOf("gc", "wii"), infos.map { it.console })
        assertEquals(listOf("runtime/dolphin/gc", "runtime/dolphin/wii"), infos.map { it.id })
        assertTrue(infos.all { it.runtimeId == "dolphin" && it.serviceName == CoreStore.RUNTIME_SERVICE })
    }
}
