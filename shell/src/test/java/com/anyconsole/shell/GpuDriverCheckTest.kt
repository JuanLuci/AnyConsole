package com.anyconsole.shell

import com.anyconsole.core.GpuDriverCheck
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.ByteOrder

class GpuDriverCheckTest {

    /**
     * A minimal 64-bit ELF: one PT_LOAD over the whole file at vaddr 0x1000 (so
     * DT_STRTAB has to be turned back into a file offset), a PT_DYNAMIC and its
     * string table.
     */
    private fun elf(vararg needed: String): ByteArray {
        val base = 0x1000L
        val strings = java.io.ByteArrayOutputStream().apply { write(0) }
        val offsets = needed.map { n -> strings.size().also { strings.write(n.toByteArray()); strings.write(0) } }
        val phoff = 64
        val dynOff = phoff + 2 * 56
        val dynSize = (needed.size + 2) * 16
        val strOff = dynOff + dynSize
        val total = strOff + strings.size()
        val b = ByteBuffer.allocate(total).order(ByteOrder.LITTLE_ENDIAN)
        b.putInt(0, 0x464c457f); b.put(4, 2); b.put(5, 1)
        b.putLong(0x20, phoff.toLong()); b.putShort(0x36, 56); b.putShort(0x38, 2)
        // PT_LOAD
        b.putInt(phoff, 1); b.putLong(phoff + 0x08, 0); b.putLong(phoff + 0x10, base); b.putLong(phoff + 0x20, total.toLong())
        // PT_DYNAMIC
        val p2 = phoff + 56
        b.putInt(p2, 2); b.putLong(p2 + 0x08, dynOff.toLong()); b.putLong(p2 + 0x10, base + dynOff); b.putLong(p2 + 0x20, dynSize.toLong())
        var d = dynOff
        for (o in offsets) { b.putLong(d, 1); b.putLong(d + 8, o.toLong()); d += 16 }
        b.putLong(d, 5); b.putLong(d + 8, base + strOff); d += 16
        b.putLong(d, 0); b.putLong(d + 8, 0)
        val out = b.array()
        strings.toByteArray().copyInto(out, strOff)
        return out
    }

    @Test
    fun readsNeeded() {
        assertEquals(listOf("libgsl.so", "libc.so"), GpuDriverCheck.needed(elf("libgsl.so", "libc.so")))
        assertEquals(emptyList<String>(), GpuDriverCheck.needed(elf()))
        assertNull(GpuDriverCheck.needed("not an elf, just text".toByteArray()))
    }

    @Test
    fun followsThePackageAndNamesWhatIsMissing() {
        // vulkan.x.so -> libgsl.so (in the package) -> liballocator-ndk.so (nowhere);
        // vulkan.x.so -> libmapperutils.so (nowhere).
        val pkg = mapOf(
            "vulkan.x.so" to elf("libgsl.so", "libmapperutils.so"),
            "libgsl.so" to elf("liballocator-ndk.so", "libgsl.so"),
        )
        assertEquals(listOf("liballocator-ndk.so", "libmapperutils.so"), GpuDriverCheck.missing("vulkan.x.so") { pkg[it] })
        assertEquals(listOf("vulkan.y.so"), GpuDriverCheck.missing("vulkan.y.so") { pkg[it] })
    }
}
