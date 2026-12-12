package com.anyconsole.shell.profile

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ProfileCoresTest {

    @Test
    fun aDownloadedCoreIsItsCatalogId() {
        assertEquals("ppsspp", ProfileCores.id("ppsspp", null))
        // The runtime id wins over whatever package serves it (the app's own core service).
        assertEquals("ppsspp", ProfileCores.id("ppsspp", "com.anyconsole.shell"))
        assertNull(ProfileCores.id("", null))
    }

    @Test
    fun ourPluginIsThePackagesLastSegment() {
        assertEquals("dolphin", ProfileCores.id(null, "works.emucore.dolphin"))
        // The older name, still installed on phones.
        assertEquals("ppsspp", ProfileCores.id(null, "com.anyconsole.core.ppsspp"))
    }

    @Test
    fun aThirdPartyPluginGetsNoProfile() {
        assertNull(ProfileCores.id(null, "org.example.dolphin"))
        assertNull(ProfileCores.id(null, "works.emucorex.dolphin"))
        assertNull(ProfileCores.id(null, null))
    }

    @Test
    fun aLongerNameGetsNoProfile() {
        assertNull(ProfileCores.id(null, "works.emucore.dolphin.beta"))
        assertNull(ProfileCores.id(null, "com.anyconsole.core.ppsspp.debug"))
        assertNull(ProfileCores.id(null, "works.emucore."))
    }
}
