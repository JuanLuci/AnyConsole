package com.anyconsole.shell.store

import androidx.compose.ui.graphics.toArgb
import com.anyconsole.shell.ui.cores.warning
import com.anyconsole.shell.ui.theme.AcColors
import com.anyconsole.shell.ui.theme.PaletteMath
import com.anyconsole.shell.ui.theme.Presets
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CoreWarningsTest {

    @Test
    fun experimentalCores() {
        for (id in listOf("cemu", "rpcs3", "vita3k", "xemu", "xenia")) {
            assertEquals(id, CoreWarning.EXPERIMENTAL, CoreWarnings.of(id))
        }
    }

    @Test
    fun heavyCores() {
        for (id in listOf("dolphin", "armsx2", "lrps2", "play", "saturn", "yabasanshiro")) {
            assertEquals(id, CoreWarning.HEAVY, CoreWarnings.of(id))
        }
    }

    @Test
    fun unknownIdHasNoLabel() {
        assertNull(CoreWarnings.of("mgba"))
        assertNull(CoreWarnings.of(""))
        // Catalog ids are matched as they are.
        assertNull(CoreWarnings.of("Dolphin"))
    }

    @Test
    fun labelsAreReadableOnTheCardInEveryPreset() {
        // Covers the dark presets and Paper, the light one.
        for (p in Presets.all) {
            val c = AcColors.of(p)
            for (w in CoreWarning.entries) {
                val ratio = PaletteMath.contrast(c.warning(w).toArgb(), c.surface.toArgb())
                assertTrue("${p.id} $w: $ratio", ratio >= 4.5)
            }
        }
    }
}
