// SPDX-License-Identifier: MIT
package com.anyconsole.core

import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * Whether a custom Vulkan driver (AdrenoTools layout) can load on this phone.
 *
 * The driver is loaded in the vendor's "sphal" linker namespace, which sees
 * the vendor and odm libraries, the VNDK of the vendor's Android version and
 * the LLNDK system libraries, but not the rest of /system. A driver built for
 * a newer vendor names libraries this phone's vendor does not have: Qualcomm's
 * 8xx builds want android.hardware.graphics.allocator-V2-ndk.so and
 * libmapperutils.so, which an Android 13 vendor (a POCO F6 Pro on Android 16)
 * lacks. The loader then fails and falls back to the stock driver without a
 * word; this check names what is missing instead.
 *
 * Only the driver's library and the libraries of the package it needs
 * (DT_NEEDED, followed through the package) are read. A file that is not a
 * 64-bit little-endian ELF is not judged.
 */
object GpuDriverCheck {

    /**
     * Libraries the driver needs that neither its package nor this phone's
     * vendor side provides. Empty means it should load. [read] returns a
     * library of the package by file name, or null if the package has no
     * such file.
     */
    fun missing(libraryName: String, read: (String) -> ByteArray?): List<String> {
        val missing = sortedSetOf<String>()
        val seen = HashSet<String>()
        val queue = ArrayDeque(listOf(libraryName))
        while (queue.isNotEmpty()) {
            val name = queue.removeFirst()
            if (!seen.add(name)) continue
            val bytes = read(name)
            if (bytes == null) {
                if (!onPhone(name)) missing += name
                continue
            }
            needed(bytes)?.let(queue::addAll)
        }
        return missing.toList()
    }

    /** [missing] for a driver unpacked in [dir]. */
    fun missing(dir: File, libraryName: String): List<String> =
        missing(libraryName) { name -> File(dir, name).takeIf { it.isFile }?.readBytes() }

    /** Whether the vendor namespace can find [name] on this phone. */
    fun onPhone(name: String): Boolean {
        if ('/' in name) return File(name).isFile
        if (vendorDirs.any { File(it, name).isFile }) return true
        return name in llndk && File("/system/lib64", name).isFile
    }

    /**
     * The vendor's own folders and its VNDK (an apex named after the vendor's
     * Android version; from Android 15 on the VNDK is gone and those libraries
     * sit in /vendor). /apex cannot be listed, but its folders can be looked up.
     */
    private val vendorDirs: List<String> by lazy {
        listOf("/odm/lib64", "/vendor/lib64", "/vendor/lib64/egl", "/vendor/lib64/hw") +
            (28..40).map { "/apex/com.android.vndk.v$it/lib64" }.filter { File(it).isDirectory }
    }

    /** System libraries every vendor namespace may link (the LLNDK). */
    private val llndk = setOf(
        "libc.so", "libm.so", "libdl.so", "libdl_android.so", "liblog.so", "libz.so",
        "libnativewindow.so", "libsync.so", "libvndksupport.so", "libbinder_ndk.so",
        "libEGL.so", "libGLESv1_CM.so", "libGLESv2.so", "libGLESv3.so", "libvulkan.so",
        "libandroid_net.so", "libmediandk.so", "libneuralnetworks.so", "libselinux.so",
        "libcgrouprc.so", "libft2.so", "libRS.so", "libapexsupport.so",
    )

    /** DT_NEEDED of a 64-bit little-endian ELF, null if it is not one. */
    fun needed(elf: ByteArray): List<String>? = runCatching { readNeeded(elf) }.getOrNull()

    private fun readNeeded(elf: ByteArray): List<String>? {
        val b = ByteBuffer.wrap(elf).order(ByteOrder.LITTLE_ENDIAN)
        if (elf.size < 64 || b.getInt(0) != 0x464c457f || elf[4].toInt() != 2 || elf[5].toInt() != 1) return null
        val phoff = b.getLong(0x20).toInt()
        val phentsize = b.getShort(0x36).toInt() and 0xffff
        val phnum = b.getShort(0x38).toInt() and 0xffff
        val loads = ArrayList<LongArray>()
        var dynOff = -1
        var dynSize = 0
        for (i in 0 until phnum) {
            val p = phoff + i * phentsize
            when (b.getInt(p)) {
                1 -> loads += longArrayOf(b.getLong(p + 0x10), b.getLong(p + 0x08), b.getLong(p + 0x20)) // vaddr, offset, filesz
                2 -> { dynOff = b.getLong(p + 0x08).toInt(); dynSize = b.getLong(p + 0x20).toInt() }
            }
        }
        if (dynOff < 0) return emptyList()
        fun fileOffset(vaddr: Long): Int {
            val seg = loads.firstOrNull { vaddr >= it[0] && vaddr < it[0] + it[2] } ?: return vaddr.toInt()
            return (vaddr - seg[0] + seg[1]).toInt()
        }
        var strtab = -1
        val names = ArrayList<Long>()
        var off = dynOff
        while (off + 16 <= dynOff + dynSize) {
            val tag = b.getLong(off)
            val value = b.getLong(off + 8)
            off += 16
            when (tag) {
                0L -> break
                1L -> names += value
                5L -> strtab = fileOffset(value)
            }
        }
        if (strtab < 0) return emptyList()
        return names.map { at ->
            val start = strtab + at.toInt()
            var end = start
            while (elf[end] != 0.toByte()) end++
            String(elf, start, end - start, Charsets.UTF_8)
        }
    }
}
