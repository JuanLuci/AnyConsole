package com.anyconsole.shell.netplay.stream

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException

class StreamTest {

    private fun bytes(write: (DataOutputStream) -> Unit): DataInputStream {
        val out = ByteArrayOutputStream()
        DataOutputStream(out).use(write)
        return DataInputStream(ByteArrayInputStream(out.toByteArray()))
    }

    private fun pad(port: Int = 0, bits: Int = 0, lx: Float = 0f, pointerFlags: Int = 0) = StreamPacket.Input(
        port = port, bits = bits, lx = lx, ly = 0f, rx = 0f, ry = 0f, l2 = 0f, r2 = 0f,
        pointerX = 0f, pointerY = 0f, pointerFlags = pointerFlags,
    )

    // ---- packets ----

    @Test
    fun everyPacketGoesAndComesBack() {
        val list = listOf(
            StreamPacket.Hello(STREAM_PROTOCOL_VERSION),
            StreamPacket.Video(seq = 7, ptsUs = 123_456L, isKeyframe = true, data = byteArrayOf(1, 2, 3)),
            StreamPacket.Audio(ptsUs = 99L, data = byteArrayOf(4, 5)),
            StreamPacket.KeyframeRequest,
            StreamPacket.Config(1280, 720, 48_000, "ps2"),
            StreamPacket.Input(
                port = 1, bits = 0x1234, lx = 0.5f, ly = -0.5f, rx = 1f, ry = -1f, l2 = 0.25f, r2 = 0.75f,
                pointerX = 0.1f, pointerY = 0.9f, pointerFlags = 1,
            ),
        )
        val stream = bytes { out -> list.forEach { StreamPacket.write(it, out) } }
        assertEquals(list, list.map { StreamPacket.read(stream) })
    }

    @Test
    fun anUnknownPacketIsAnErrorNotASilentSkip() {
        try {
            StreamPacket.read(bytes { it.writeByte(99) })
            fail("expected IOException")
        } catch (_: IOException) {
        }
    }

    @Test
    fun aVideoPacketThatClaimsToBeHugeIsRefusedBeforeAllocating() {
        val stream = bytes { out ->
            out.writeByte(1)
            out.writeInt(1)
            out.writeLong(0)
            out.writeBoolean(true)
            out.writeInt(Int.MAX_VALUE)
        }
        try {
            StreamPacket.read(stream)
            fail("expected IOException")
        } catch (_: IOException) {
        }
    }

    // ---- guest input ----

    @Test
    fun theGuestKeepsItsPortWhenFreeOtherwiseTheFirstFree() {
        val free = GuestInput(hostPortsInUse = { setOf(0) })
        assertEquals(2, free.onGuestInput(pad(port = 2, bits = 1), 0)?.port)
        val taken = GuestInput(hostPortsInUse = { setOf(0, 1) })
        assertEquals(2, taken.onGuestInput(pad(port = 0, bits = 1), 0)?.port)
        val outOfRange = GuestInput(hostPortsInUse = { setOf(0) })
        assertEquals(1, outOfRange.onGuestInput(pad(port = 9, bits = 1), 0)?.port)
    }

    @Test
    fun noFreePortMeansNoInput() {
        val full = GuestInput(hostPortsInUse = { setOf(0, 1, 2, 3) })
        assertNull(full.onGuestInput(pad(bits = 1), 0))
    }

    @Test
    fun theAssignedPortSticksEvenIfAnotherPadAppearsLater() {
        var used = setOf(0)
        val guest = GuestInput(hostPortsInUse = { used })
        assertEquals(1, guest.onGuestInput(pad(port = 1, bits = 1), 0)?.port)
        used = setOf(0, 1)
        assertEquals(1, guest.onGuestInput(pad(port = 1, bits = 2), 10)?.port)
    }

    @Test
    fun aVanishedGuestReleasesEverythingOnce() {
        val guest = GuestInput(hostPortsInUse = { emptySet() }, timeoutMs = 2000)
        guest.onGuestInput(pad(port = 0, bits = 0x10, lx = 1f, pointerFlags = 1), 1000)
        assertNull(guest.tick(2500))
        val released = guest.tick(3000)!!
        assertEquals(0, released.port)
        assertEquals(0, released.bits)
        assertEquals(0f, released.lx, 0f)
        assertEquals(0, released.pointerFlags)
        assertNull(guest.tick(9000))
        // Back again: it keeps the port and can time out again.
        guest.onGuestInput(pad(port = 0, bits = 1), 10_000)
        assertEquals(0, guest.tick(12_000)!!.bits)
    }

    @Test
    fun aGuestWithNothingPressedNeedsNoRelease() {
        val guest = GuestInput(hostPortsInUse = { emptySet() }, timeoutMs = 2000)
        guest.onGuestInput(pad(bits = 0), 0)
        assertNull(guest.tick(5000))
    }

    // ---- jitter policy ----

    private fun JitterPolicy.video(seq: Int, key: Boolean, ageUs: Long = 0, clock: Long = 1_000_000): Decision =
        onVideo(seq, ptsUs = clock - ageUs, isKeyframe = key, clockUs = clock)

    @Test
    fun theFirstFrameMustBeAKeyframe() {
        val policy = JitterPolicy()
        assertTrue(policy.needsKeyframe())
        assertEquals(Decision.DROP, policy.video(1, key = false))
        assertEquals(Decision.RENDER, policy.video(2, key = true))
        assertFalse(policy.needsKeyframe())
    }

    @Test
    fun anOrderedStreamRendersEverything() {
        val policy = JitterPolicy()
        assertEquals(Decision.RENDER, policy.video(1, key = true))
        for (seq in 2..10) assertEquals(Decision.RENDER, policy.video(seq, key = false))
        assertFalse(policy.needsKeyframe())
    }

    @Test
    fun aGapAsksForAKeyframeAndDropsUntilItComes() {
        val policy = JitterPolicy()
        policy.video(1, key = true)
        policy.video(2, key = false)
        // 3 and 4 were lost.
        assertEquals(Decision.DROP, policy.video(5, key = false))
        assertTrue(policy.needsKeyframe())
        assertEquals(Decision.DROP, policy.video(6, key = false))
        assertEquals(Decision.RENDER, policy.video(7, key = true))
        assertFalse(policy.needsKeyframe())
        assertEquals(Decision.RENDER, policy.video(8, key = false))
    }

    @Test
    fun aLateOrRepeatedPacketIsDroppedWithoutBreakingTheStream() {
        val policy = JitterPolicy()
        policy.video(1, key = true)
        policy.video(2, key = false)
        assertEquals(Decision.DROP, policy.video(2, key = false))
        assertEquals(Decision.DROP, policy.video(1, key = true))
        assertFalse(policy.needsKeyframe())
        assertEquals(Decision.RENDER, policy.video(3, key = false))
    }

    @Test
    fun aStaleFrameIsDroppedAndTheStreamNeedsANewKeyframe() {
        val policy = JitterPolicy(maxFrameAgeUs = 100_000)
        policy.video(1, key = true)
        assertEquals(Decision.DROP, policy.video(2, key = false, ageUs = 250_000))
        // The decoder never saw frame 2, so what follows would be garbage.
        assertTrue(policy.needsKeyframe())
        assertEquals(Decision.DROP, policy.video(3, key = false))
        assertEquals(Decision.RENDER, policy.video(4, key = true))
    }

    @Test
    fun aStaleKeyframeIsDroppedAndAnotherOneIsAskedFor() {
        val policy = JitterPolicy(maxFrameAgeUs = 100_000)
        assertEquals(Decision.RENDER, policy.video(1, key = true))
        assertEquals(Decision.DROP, policy.video(2, key = true, ageUs = 250_000))
        assertTrue(policy.needsKeyframe())
        assertEquals(Decision.DROP, policy.video(3, key = false))
        assertEquals(Decision.RENDER, policy.video(4, key = true))
    }

    @Test
    fun latenessIsMeasuredAgainstTheBestTheLinkShowedNotAgainstTheOtherDevicesClock() {
        val policy = JitterPolicy(maxFrameAgeUs = 100_000)
        // The host's timestamps are 5 s behind the guest's clock; that offset means nothing.
        assertEquals(Decision.RENDER, policy.onVideo(1, ptsUs = 1_000, isKeyframe = true, clockUs = 5_001_000))
        assertEquals(Decision.RENDER, policy.onVideo(2, ptsUs = 17_000, isKeyframe = false, clockUs = 5_017_000))
        // Same offset plus 200 ms: that frame really is late.
        assertEquals(Decision.DROP, policy.onVideo(3, ptsUs = 33_000, isKeyframe = false, clockUs = 5_233_000))
        assertTrue(policy.needsKeyframe())
    }

    @Test
    fun resetStartsOver() {
        val policy = JitterPolicy()
        policy.video(1, key = true)
        policy.reset()
        assertTrue(policy.needsKeyframe())
        assertEquals(Decision.DROP, policy.video(1, key = false))
        assertEquals(Decision.RENDER, policy.video(2, key = true))
    }

    // ---- host ----

    @Test
    fun theEncodedPictureFitsAndStaysInMultiplesOf16() {
        // A phone's full screen is scaled down to 1280 on the long side.
        assertEquals(1280 to 576, StreamHost.encodedSize(2400, 1080))
        // Smaller than the limit: only rounded down to a multiple of 16.
        assertEquals(640 to 448, StreamHost.encodedSize(640, 455))
        // Nothing to copy yet: the smallest picture the encoder takes.
        assertEquals(16 to 16, StreamHost.encodedSize(0, 0))
    }

    @Test
    fun releasingTheGuestSendsANeutralPadOnce() {
        val guest = GuestInput(hostPortsInUse = { setOf(0) })
        assertNull(guest.release())
        guest.onGuestInput(pad(port = 1, bits = 0x20, lx = 1f), 0)
        val neutral = guest.release()
        assertEquals(1, neutral?.port)
        assertEquals(0, neutral?.bits)
        assertEquals(0f, neutral?.lx)
        assertNull(guest.release())
    }
}
