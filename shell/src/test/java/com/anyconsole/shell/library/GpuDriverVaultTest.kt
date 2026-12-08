package com.anyconsole.shell.library

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class GpuDriverVaultTest {

    @Test
    fun driverAtTheRoot() {
        assertTrue(GpuDriverVault.looksLikeDriver(listOf("meta.json", "vulkan.adreno.so")))
    }

    @Test
    fun driverOneFolderDown() {
        assertTrue(GpuDriverVault.looksLikeDriver(listOf("Turnip-25/meta.json", "Turnip-25/libvulkan_freedreno.so", "Turnip-25/README.md")))
    }

    @Test
    fun libraryMustSitNextToMeta() {
        assertFalse(GpuDriverVault.looksLikeDriver(listOf("meta.json", "lib/vulkan.adreno.so")))
        assertFalse(GpuDriverVault.looksLikeDriver(listOf("a/meta.json", "b/vulkan.adreno.so")))
    }

    @Test
    fun metaTwoFoldersDownIsNotADriver() {
        assertFalse(GpuDriverVault.looksLikeDriver(listOf("a/b/meta.json", "a/b/vulkan.adreno.so")))
    }

    @Test
    fun gamesAndEmptyZipsAreNotDrivers() {
        assertFalse(GpuDriverVault.looksLikeDriver(listOf("Sonic.md")))
        assertFalse(GpuDriverVault.looksLikeDriver(listOf("vulkan.adreno.so")))
        assertFalse(GpuDriverVault.looksLikeDriver(emptyList()))
    }

    @Test
    fun pathsLeavingTheZipAreRejected() {
        assertFalse(GpuDriverVault.looksLikeDriver(listOf("meta.json", "vulkan.adreno.so", "../evil.so")))
        assertFalse(GpuDriverVault.looksLikeDriver(listOf("/meta.json", "/vulkan.adreno.so")))
    }
}
