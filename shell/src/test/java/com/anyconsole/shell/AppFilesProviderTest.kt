package com.anyconsole.shell

import com.anyconsole.core.AppFilesProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.File
import java.nio.file.Files

class AppFilesProviderTest {

    @Test
    fun idsStayInsideTheBaseFolder() {
        val base = Files.createTempDirectory("acfiles").toFile().canonicalFile
        File(base, "system/dc").mkdirs()
        val bios = File(base, "system/dc/dc_boot.bin").apply { writeText("x") }

        assertEquals("app", AppFilesProvider.docId(base, base))
        assertEquals("app/system/dc/dc_boot.bin", AppFilesProvider.docId(base, bios))
        assertEquals(base, AppFilesProvider.resolve(base, "app"))
        assertEquals(bios, AppFilesProvider.resolve(base, "app/system/dc/dc_boot.bin"))

        assertNull(AppFilesProvider.resolve(base, ""))
        assertNull(AppFilesProvider.resolve(base, "app/../etc"))
        assertNull(AppFilesProvider.resolve(base, "app/system/../../x"))
        assertNull(AppFilesProvider.resolve(base, "/data/x"))
        assertNull(AppFilesProvider.resolve(base, "outro/x"))
        assertNull(AppFilesProvider.resolve(base, "app//x"))

        assertEquals("a.bin", AppFilesProvider.safeName(" a.bin "))
        assertNull(AppFilesProvider.safeName(".."))
        assertNull(AppFilesProvider.safeName("a/b"))
        base.deleteRecursively()
    }
}
