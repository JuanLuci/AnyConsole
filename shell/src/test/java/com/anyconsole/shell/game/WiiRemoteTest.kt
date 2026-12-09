package com.anyconsole.shell.game

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class WiiRemoteTest {

    private fun image(magic: String, at: Int, id: String): ByteArray {
        val head = ByteArray(WiiRemote.HEAD_SIZE)
        magic.forEachIndexed { i, ch -> head[i] = ch.code.toByte() }
        id.forEachIndexed { i, ch -> head[at + i] = ch.code.toByte() }
        return head
    }

    @Test
    fun discIdInEachFormat() {
        assertEquals("RM8E01", WiiRemote.discId(image("", 0, "RM8E01")))
        assertEquals("SSQP01", WiiRemote.discId(image("WBFS", 0x200, "SSQP01")))
        assertEquals("RMCE01", WiiRemote.discId(image("RVZ\u0001", 0x58, "RMCE01")))
        assertEquals("SMNE01", WiiRemote.discId(image("WIA\u0001", 0x58, "SMNE01")))
        assertNull(WiiRemote.discId(ByteArray(WiiRemote.HEAD_SIZE)))
        assertNull(WiiRemote.discId("RM8".toByteArray()))
    }

    @Test
    fun sidewaysByDefaultForPartyGames() {
        assertEquals(WiiRemote.SIDEWAYS, WiiRemote.defaultFor("RM8P01"))
        assertEquals(WiiRemote.UPRIGHT, WiiRemote.defaultFor("RMGE01"))
        assertEquals(WiiRemote.UPRIGHT, WiiRemote.defaultFor(null))
        assertEquals(WiiRemote.UPRIGHT, WiiRemote.CLASSIC.next())
        assertTrue(WiiRemote.SIDEWAYS.takesMotion)
        assertFalse(WiiRemote.NUNCHUK.takesMotion)
    }

    private fun assertVec(expected: FloatArray, actual: FloatArray) {
        for (i in 0..2) assertEquals("[$i] of ${actual.toList()}", expected[i], actual[i], 1e-3f)
    }

    @Test
    fun rotationTakesGravityUp() {
        for (g in listOf(floatArrayOf(0f, 0f, 1f), floatArrayOf(1f, 0f, 0f), floatArrayOf(0.3f, -0.8f, 0.5f), floatArrayOf(0f, 0.1f, -1f))) {
            val m = WiiMotion.rotationToUp(g)
            val len = kotlin.math.sqrt(g[0] * g[0] + g[1] * g[1] + g[2] * g[2])
            val out = FloatArray(3) { i -> (m[i * 3] * g[0] + m[i * 3 + 1] * g[1] + m[i * 3 + 2] * g[2]) / len }
            assertVec(floatArrayOf(0f, 0f, 1f), out)
        }
    }

    @Test
    fun stickMovesThePointerAndLeavesItThere() {
        val pos = floatArrayOf(0.5f, 0.5f)
        WiiAim.step(pos, 0.1f, -0.1f, 1f)
        assertVec(floatArrayOf(0.5f, 0.5f, 0f), floatArrayOf(pos[0], pos[1], 0f))
        WiiAim.step(pos, 1f, 0f, 0.1f)
        assertTrue(pos[0] > 0.55f && pos[1] == 0.5f)
        // Just past the dead zone it still creeps; the same push moves as far up as across.
        val slow = floatArrayOf(0.5f, 0.5f)
        WiiAim.step(slow, 0.2f, 0f, 1f, aspect = 1f)
        assertTrue(slow[0] > 0.55f && slow[0] < 0.75f)
        val up = floatArrayOf(0.5f, 0.5f)
        WiiAim.step(up, 0f, -0.2f, 1f, aspect = 1f)
        assertEquals(slow[0] - 0.5f, 0.5f - up[1], 1e-5f)
        val there = pos[0]
        WiiAim.step(pos, 0f, 0f, 1f)
        assertEquals("let go, it stays", there, pos[0], 0f)
        WiiAim.step(pos, 1f, -1f, 10f)
        assertEquals(1f, pos[0], 0f)
        assertEquals(0f, pos[1], 0f)
    }

    @Test
    fun shouldersPressAAndBUpright() {
        val r1 = com.anyconsole.core.ICore.BUTTON_R1
        val l1 = com.anyconsole.core.ICore.BUTTON_L1
        val a = com.anyconsole.core.ICore.BUTTON_A
        val b = com.anyconsole.core.ICore.BUTTON_B
        assertEquals(r1 or a, WiiAim.buttons(r1, WiiRemote.UPRIGHT))
        assertEquals(l1 or b, WiiAim.buttons(l1, WiiRemote.UPRIGHT))
        assertEquals(r1, WiiAim.buttons(r1, WiiRemote.NUNCHUK))
    }

    @Test
    fun steeringTheSidewaysPhoneTiltsTheRemotesLength() {
        val m = WiiMotion().apply { sideways = true }
        repeat(WiiMotion.CALIBRATION) { m.onAccel(0f, WiiMotion.GRAVITY, 0f) }
        // Turned 30 degrees like a steering wheel (around the screen's normal):
        // one end of the remote goes down, which is its y; x stays level.
        val s = WiiMotion.GRAVITY * 0.5f
        val c = WiiMotion.GRAVITY * 0.8660254f
        m.onAccel(s, c, 0f)
        assertVec(floatArrayOf(0f, 0.5f, 0.8660254f), m.accel)
        // Tilting it forward and back instead moves x, not y.
        m.onAccel(0f, c, s)
        assertEquals(0f, m.accel[1], 1e-4f)
    }

    @Test
    fun theHeldPoseBecomesRest() {
        val m = WiiMotion().apply { sideways = true }
        // Phone held up in front of the face: gravity pulls along the screen's y.
        repeat(WiiMotion.CALIBRATION - 1) { assertFalse(m.onAccel(0f, 9.8f, 0f)) }
        assertFalse("no gyro before the pose is known", m.onGyro(1f, 0f, 0f))
        assertTrue(m.onAccel(0f, 9.80665f, 0f))
        assertVec(floatArrayOf(0f, 0f, 1f), m.accel)
        // Turning it like a steering wheel (around the screen's normal) is a
        // turn around the remote's x once the pose is at rest.
        assertTrue(m.onGyro(0f, 0f, 2f))
        assertEquals(0f, m.gyro[2], 1e-3f)
        assertEquals(2f, kotlin.math.abs(m.gyro[0]) + kotlin.math.abs(m.gyro[1]), 1e-3f)
        m.reset()
        assertVec(floatArrayOf(0f, 0f, 1f), m.accel)
        assertFalse(m.onGyro(1f, 0f, 0f))
    }
}
