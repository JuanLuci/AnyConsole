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
    fun messagesGoAndComeBack() {
        val list = listOf(
            NetMessage.Hello(NetMessage.PROTOCOL, "core:dolphin", "abc123", "POCO"),
            NetMessage.Ping(7, 123_456_789L),
            NetMessage.Pong(7, 123_456_789L),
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

    /** The next state of type [T], skipping others (Connecting); fails after 5 s. */
    private inline fun <reified T : NetState> next(q: LinkedBlockingQueue<NetState>): T {
        while (true) {
            val s = q.poll(5, TimeUnit.SECONDS) ?: throw AssertionError("no ${T::class.simpleName}")
            if (s is T) return s
            if (s is NetState.Failed) throw AssertionError("failed: ${s.message}")
        }
    }
}
