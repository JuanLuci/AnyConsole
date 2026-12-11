package com.anyconsole.shell.netplay

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

class NetplayTest {

    @Test
    fun theDelayFollowsThePing() {
        // No ping yet: the default.
        assertEquals(NetLink.DEFAULT_INPUT_DELAY, NetLink.delayForPing(null))
        // A good LAN: one frame is enough to cover the trip.
        assertEquals(1, NetLink.delayForPing(5))
        assertEquals(1, NetLink.delayForPing(30))
        // About 60 ms round trip is two frames each way: two frames of delay.
        assertEquals(2, NetLink.delayForPing(60))
        // A long link is capped: past that the rollback takes over.
        assertEquals(NetLink.MAX_AUTO_DELAY, NetLink.delayForPing(150))
        assertEquals(NetLink.MAX_AUTO_DELAY, NetLink.delayForPing(2000))
    }

    @Test
    fun theLinkQualityFollowsThePingAndItsSpikes() {
        // Nothing measured yet: no badge.
        assertEquals(null, NetLink.linkQuality(null, null))
        assertEquals(LinkQuality.Good, NetLink.linkQuality(6, 20))
        // A calm average with one spike is not good any more.
        assertEquals(LinkQuality.Fair, NetLink.linkQuality(10, 120))
        assertEquals(LinkQuality.Fair, NetLink.linkQuality(60, 70))
        assertEquals(LinkQuality.Poor, NetLink.linkQuality(10, 400))
        assertEquals(LinkQuality.Poor, NetLink.linkQuality(150, 150))
        // The last ping counts even if the window has not caught up.
        assertEquals(LinkQuality.Poor, NetLink.linkQuality(300, null))
    }

    @Test
    fun messagesGoAndComeBack() {
        val list = listOf(
            NetMessage.Hello(NetMessage.PROTOCOL, "core:dolphin", "abc123", "POCO"),
            NetMessage.Ping(7, 123_456_789L),
            NetMessage.Pong(7, 123_456_789L),
            NetMessage.Begin(2, 2, 8, -42L, byteArrayOf(1, 2, 3, -1)),
            NetMessage.Lines(7, "I 0 5 16 0 0 0 0 0 0\nC 60 12345678901234567890\n"),
            NetMessage.End,
        )
        val bytes = ByteArrayOutputStream()
        DataOutputStream(bytes).use { out -> list.forEach { NetMessage.write(out, it) } }
        val input = DataInputStream(ByteArrayInputStream(bytes.toByteArray()))
        assertEquals(list, list.map { NetMessage.read(input) })
    }

    @Test
    fun sameCoreAndGameOrWhyNot() {
        val me = NetIdentity("core:a", "game1", "me")
        assertNull(me.mismatch(me.copy(name = "other").hello()))
        assertEquals(Mismatch.CORE, me.mismatch(me.copy(core = "core:b").hello()))
        assertEquals(Mismatch.GAME, me.mismatch(me.copy(game = "game2").hello()))
        assertEquals(Mismatch.PROTOCOL, me.mismatch(me.hello().copy(protocol = NetMessage.PROTOCOL + 1)))
    }

    @Test
    fun fingerprintLooksAtSizeHeadAndTail() {
        val file = ByteArray(3 * GameFingerprint.CHUNK) { (it % 251).toByte() }
        fun of(f: ByteArray) = GameFingerprint.of(f.size.toLong()) { at, n -> f.copyOfRange(at.toInt(), at.toInt() + n) }
        val base = of(file)
        assertEquals(base, of(file.copyOf()))
        assertNotEquals("end changed", base, of(file.copyOf().also { it[it.size - 1] = 9 }))
        assertNotEquals("start changed", base, of(file.copyOf().also { it[0] = 9 }))
        assertNotEquals("size changed", base, of(file.copyOf(file.size - 1)))
        // A small file is read once.
        assertEquals(64, of(ByteArray(10)).length)
    }

    @Test
    fun addressesAndTargets() {
        assertTrue(LocalAddresses.isTailscale("100.101.102.103"))
        assertFalse(LocalAddresses.isTailscale("100.20.1.1"))
        assertFalse(LocalAddresses.isTailscale("192.168.1.13"))
        assertEquals("192.168.1.13" to LocalAddresses.DEFAULT_PORT, LocalAddresses.parseTarget(" 192.168.1.13 "))
        assertEquals("pc.tail" to 5000, LocalAddresses.parseTarget("pc.tail:5000"))
        assertNull(LocalAddresses.parseTarget(""))
        assertNull(LocalAddresses.parseTarget("1.2.3.4:99999"))
    }

    @Test
    fun twoSidesConnectAndPing() {
        val me = NetIdentity("core:a", "game1", "host")
        val hostStates = LinkedBlockingQueue<NetState>()
        val guestStates = LinkedBlockingQueue<NetState>()
        val host = NetLink({ me }, hostStates::add)
        host.host(port = 0, addresses = { emptyList() })
        val waiting = hostStates.poll(5, TimeUnit.SECONDS) as NetState.Waiting
        val guest = NetLink({ me.copy(name = "guest") }, guestStates::add)
        guest.join("127.0.0.1", waiting.port)
        try {
            assertEquals(NetState.Connected("guest", null), next<NetState.Connected>(hostStates))
            // The first pong carries a round trip.
            val ping = generateSequence { next<NetState.Connected>(guestStates) }.first { it.pingMs != null }
            assertEquals("host", ping.peer)
        } finally {
            host.close()
            guest.close()
        }
    }

    @Test
    fun anotherGameIsRefusedOnBothSides() {
        val hostStates = LinkedBlockingQueue<NetState>()
        val guestStates = LinkedBlockingQueue<NetState>()
        val host = NetLink({ NetIdentity("core:a", "game1", "host") }, hostStates::add)
        host.host(port = 0, addresses = { emptyList() })
        val port = (hostStates.poll(5, TimeUnit.SECONDS) as NetState.Waiting).port
        val guest = NetLink({ NetIdentity("core:a", "game2", "guest") }, guestStates::add)
        guest.join("127.0.0.1", port)
        try {
            assertEquals(NetState.Refused(Mismatch.GAME, "guest"), next<NetState.Refused>(hostStates))
            assertEquals(NetState.Refused(Mismatch.GAME, "host"), next<NetState.Refused>(guestStates))
        } finally {
            host.close()
            guest.close()
        }
    }

    @Test
    fun aStateThatClaimsToBeHugeIsRefusedBeforeAllocating() {
        val bytes = ByteArrayOutputStream()
        DataOutputStream(bytes).use { out ->
            out.writeByte(4)
            repeat(3) { out.writeInt(1) }
            out.writeLong(5)
            out.writeInt(Int.MAX_VALUE)
        }
        try {
            NetMessage.read(DataInputStream(ByteArrayInputStream(bytes.toByteArray())))
            throw AssertionError("expected IOException")
        } catch (_: java.io.IOException) {
        }
    }

    /** A core that only records what it was asked, and says what it was told to say. */
    private class FakeBridge(private val state: ByteArray? = byteArrayOf(9, 8, 7)) : PlayBridge {
        val started = LinkedBlockingQueue<String>()
        val pushed = LinkedBlockingQueue<String>()
        val say = LinkedBlockingQueue<String>()

        @Volatile var stopped = false

        override fun startHost(players: Int, inputDelay: Int, window: Int): ByteArray? {
            if (state != null) started.add("host $players $inputDelay $window")
            return state
        }

        override fun startGuest(players: Int, inputDelay: Int, window: Int, state: ByteArray): Boolean {
            started.add("guest $players $inputDelay $window ${state.toList()}")
            return true
        }

        override fun push(lines: String) {
            pushed.add(lines)
        }

        override fun pull(): String = say.poll() ?: ""

        override fun stop() {
            stopped = true
        }
    }

    private fun connected(hostBridge: PlayBridge, guestBridge: PlayBridge, block: (NetLink, NetLink, LinkedBlockingQueue<NetState>, LinkedBlockingQueue<NetState>) -> Unit) {
        val me = NetIdentity("core:a", "game1", "host")
        val hostStates = LinkedBlockingQueue<NetState>()
        val guestStates = LinkedBlockingQueue<NetState>()
        val host = NetLink({ me }, hostStates::add).also { it.bridge = hostBridge }
        host.host(port = 0, addresses = { emptyList() })
        val waiting = hostStates.poll(5, TimeUnit.SECONDS) as NetState.Waiting
        val guest = NetLink({ me.copy(name = "guest") }, guestStates::add).also { it.bridge = guestBridge }
        guest.join("127.0.0.1", waiting.port)
        try {
            next<NetState.Connected>(hostStates)
            next<NetState.Connected>(guestStates)
            block(host, guest, hostStates, guestStates)
        } finally {
            host.close()
            guest.close()
        }
    }

    @Test
    fun theHostStartsBothCoresFromItsStateAndPadsCrossOver() {
        val hostCore = FakeBridge()
        val guestCore = FakeBridge()
        connected(hostCore, guestCore) { host, _, hostStates, guestStates ->
            host.play(inputDelay = 2, window = 8)
            assertEquals("host 2 2 8", hostCore.started.poll(5, TimeUnit.SECONDS))
            assertEquals("guest 2 2 8 [9, 8, 7]", guestCore.started.poll(5, TimeUnit.SECONDS))
            next<NetState.Playing>(hostStates)
            next<NetState.Playing>(guestStates)
            // Each core's lines reach the other one; the desync line stays with the shell.
            hostCore.say.add("I 0 2 16 0 0 0 0 0 0\nC 60 99\n")
            assertEquals("I 0 2 16 0 0 0 0 0 0\nC 60 99\n", guestCore.pushed.poll(5, TimeUnit.SECONDS))
            guestCore.say.add("D 60\nI 1 2 32 0 0 0 0 0 0\n")
            assertEquals("I 1 2 32 0 0 0 0 0 0\n", hostCore.pushed.poll(5, TimeUnit.SECONDS))
            val desync = generateSequence { next<NetState.Playing>(guestStates) }.first { it.desyncFrame != null }
            assertEquals(60, desync.desyncFrame)
        }
    }

    @Test
    fun aCoreThatCantPlayIsToldAndTheConnectionStays() {
        connected(FakeBridge(state = null), FakeBridge()) { host, _, hostStates, _ ->
            host.play()
            assertEquals(NetState.Unsupported, next<NetState.Unsupported>(hostStates))
        }
    }

    @Test
    fun stoppingEndsItOnBothSides() {
        val hostCore = FakeBridge()
        val guestCore = FakeBridge()
        connected(hostCore, guestCore) { host, _, hostStates, guestStates ->
            host.play()
            next<NetState.Playing>(guestStates)
            host.stopPlaying()
            // The guest hears it a moment later (older Connected states may still be queued).
            val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5)
            while (!guestCore.stopped && System.nanoTime() < deadline) Thread.sleep(10)
            assertTrue(hostCore.stopped)
            assertTrue(guestCore.stopped)
        }
    }

    /** The next state of type [T], skipping others (Connecting); fails after 5 s. */
    private inline fun <reified T : NetState> next(q: LinkedBlockingQueue<NetState>): T {
        while (true) {
            val s = q.poll(5, TimeUnit.SECONDS) ?: throw AssertionError("no ${T::class.simpleName}")
            if (s is T) return s
            if (s is NetState.Failed) throw AssertionError("failed: ${s.message}")
        }
    }
}
