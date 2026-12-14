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
            NetMessage.Options(listOf("mgba_skip_bios" to "OFF", "é" to "")),
            NetMessage.Options(emptyList()),
        )
        val bytes = ByteArrayOutputStream()
        DataOutputStream(bytes).use { out -> list.forEach { NetMessage.write(out, it) } }
        val input = DataInputStream(ByteArrayInputStream(bytes.toByteArray()))
        assertEquals(list, list.map { NetMessage.read(input) })
    }

    private fun bytesOf(m: NetMessage): ByteArray =
        ByteArrayOutputStream().also { b -> DataOutputStream(b).use { NetMessage.write(it, m) } }.toByteArray()

    private fun readBytes(vararg bytes: Int): NetMessage =
        NetMessage.read(DataInputStream(ByteArrayInputStream(ByteArray(bytes.size) { bytes[it].toByte() })))

    private fun assertRefused(vararg bytes: Int) {
        try {
            readBytes(*bytes)
            throw AssertionError("expected IOException")
        } catch (_: java.io.IOException) {
        }
    }

    @Test
    fun optionsAreTheBytesTheWindowsSideReads() {
        // The same bytes are checked in runtime/winhost/src/netlink.rs: tag, size of what follows,
        // count, then each key and value as writeUTF.
        val m = NetMessage.Options(listOf("a" to "1", "é" to "x"))
        val want = intArrayOf(7, 0, 0, 0, 17, 0, 0, 0, 2, 0, 1, 'a'.code, 0, 1, '1'.code, 0, 2, 0xC3, 0xA9, 0, 1, 'x'.code)
        assertEquals(want.toList(), bytesOf(m).map { it.toInt() and 0xFF })
        assertEquals(m, readBytes(*want))
    }

    @Test
    fun optionsTooBigAreRefusedBeforeAllocating() {
        // The same bytes are checked in runtime/winhost/src/netlink.rs: a size one past the limit.
        assertEquals(65536, NetMessage.MAX_OPTIONS)
        assertRefused(7, 0, 1, 0, 1)
        // A negative size, a count the body can't hold, bytes left over, a negative count.
        assertRefused(7, 0xFF, 0xFF, 0xFF, 0xFF)
        assertRefused(7, 0, 0, 0, 4, 0x7F, 0xFF, 0xFF, 0xFF)
        assertRefused(7, 0, 0, 0, 5, 0, 0, 0, 0, 9)
        assertRefused(7, 0, 0, 0, 4, 0xFF, 0xFF, 0xFF, 0xFF)
    }

    @Test
    fun optionsThatDoNotFitAreLeftOut() {
        // 300 options of about 230 bytes: only what fits in MAX_OPTIONS goes.
        val options = (0 until 300).map { "key%03d".format(it) to "v".repeat(220) }
        val wire = bytesOf(NetMessage.Options(options))
        assertTrue(wire.size <= 1 + 4 + NetMessage.MAX_OPTIONS)
        val got = (NetMessage.read(DataInputStream(ByteArrayInputStream(wire))) as NetMessage.Options).options
        assertTrue("${got.size}", got.size in 201..299)
        assertEquals(options.take(got.size), got)
        // One too long for writeUTF is left out; the rest still go.
        val huge = listOf("big" to "x".repeat(70_000), "small" to "1")
        assertEquals(NetMessage.Options(listOf("small" to "1")), NetMessage.read(DataInputStream(ByteArrayInputStream(bytesOf(NetMessage.Options(huge))))))
    }

    @Test
    fun equalOptionsDifferInNothing() {
        val a = listOf("region" to "NTSC", "bios" to "on")
        assertEquals(emptyList<OptionDiff>(), OptionDiff.between(a, a))
        assertEquals("no options on one side: nothing to compare", emptyList<OptionDiff>(), OptionDiff.between(emptyList(), a))
    }

    @Test
    fun differentValuesAreListedWithBothSides() {
        val here = listOf("region" to "NTSC", "bios" to "on", "speed" to "1x")
        val there = listOf("speed" to "2x", "region" to "PAL", "bios" to "on")
        assertEquals(
            "in this side's order",
            listOf(OptionDiff("region", "NTSC", "PAL"), OptionDiff("speed", "1x", "2x")),
            OptionDiff.between(here, there),
        )
    }

    @Test
    fun aKeyOnlyOneSideHasIsNoWarning() {
        val here = listOf("region" to "NTSC", "pc_only" to "a")
        val there = listOf("region" to "NTSC", "phone_only" to "b")
        assertEquals(emptyList<OptionDiff>(), OptionDiff.between(here, there))
    }

    @Test
    fun anIgnoredKeyIsNoWarning() {
        val here = listOf("renderer" to "gl", "region" to "NTSC")
        val there = listOf("renderer" to "vulkan", "region" to "PAL")
        assertEquals(listOf(OptionDiff("region", "NTSC", "PAL")), OptionDiff.between(here, there, ignored = setOf("renderer")))
        assertTrue("each key needs a link to the core's code that shows it", OptionDiff.IGNORED.isEmpty())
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
    fun differentOptionsAreAWarningOnBothSidesNotARefusal() {
        val hostStates = LinkedBlockingQueue<NetState>()
        val guestStates = LinkedBlockingQueue<NetState>()
        val host = NetLink({ NetIdentity("core:a", "game1", "host", listOf("region" to "NTSC", "bios" to "on")) }, hostStates::add)
        host.host(port = 0, addresses = { emptyList() })
        val port = (hostStates.poll(5, TimeUnit.SECONDS) as NetState.Waiting).port
        val guest = NetLink({ NetIdentity("core:a", "game1", "guest", listOf("bios" to "on", "region" to "PAL")) }, guestStates::add)
        guest.join("127.0.0.1", port)
        try {
            assertEquals(listOf(OptionDiff("region", "NTSC", "PAL")), next<NetState.Connected>(hostStates).optionDiffs)
            assertEquals(listOf(OptionDiff("region", "PAL", "NTSC")), next<NetState.Connected>(guestStates).optionDiffs)
        } finally {
            host.close()
            guest.close()
        }
    }

    @Test
    fun aDifferenceThatAppearsIsTheOneNotThereBefore() {
        val region = OptionDiff("region", "NTSC", "PAL")
        val bios = OptionDiff("bios", "on", "off")
        assertEquals(listOf(bios), OptionDiff.appeared(listOf(region), listOf(region, bios)))
        // The same key with another value on the other side is not new; one going away is not either.
        assertEquals(emptyList<OptionDiff>(), OptionDiff.appeared(listOf(region), listOf(region.copy(there = "JP"))))
        assertEquals(emptyList<OptionDiff>(), OptionDiff.appeared(listOf(region, bios), listOf(region)))
    }

    @Test
    fun theKeysThatDifferedStayInTheOrderTheyCame() {
        val keys = OptionDiff.keysSoFar(emptyList(), listOf(OptionDiff("region", "NTSC", "PAL")))
        assertEquals(listOf("region"), keys)
        // Changed back: the key stays.
        assertEquals(listOf("region"), OptionDiff.keysSoFar(keys, emptyList()))
        assertEquals(listOf("region", "bios"), OptionDiff.keysSoFar(keys, listOf(OptionDiff("bios", "on", "off"), OptionDiff("region", "a", "b"))))
    }

    @Test
    fun longKeysAndValuesAreCutOnScreen() {
        assertEquals("NTSC", OptionDiff.shorten("NTSC", OptionDiff.VALUE_MAX))
        assertEquals("x".repeat(24), OptionDiff.shorten("x".repeat(24), 24))
        assertEquals("v".repeat(23) + "…", OptionDiff.shorten("v".repeat(1000), 24))
        // Counted in characters, as on Windows: an emoji is one.
        assertEquals("😀".repeat(23) + "…", OptionDiff.shorten("😀".repeat(30), 24))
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

    private fun connected(
        hostBridge: PlayBridge,
        guestBridge: PlayBridge,
        guestOptions: List<Pair<String, String>> = emptyList(),
        block: (NetLink, NetLink, LinkedBlockingQueue<NetState>, LinkedBlockingQueue<NetState>) -> Unit,
    ) {
        val me = NetIdentity("core:a", "game1", "host", listOf("region" to "NTSC"))
        val hostStates = LinkedBlockingQueue<NetState>()
        val guestStates = LinkedBlockingQueue<NetState>()
        val host = NetLink({ me }, hostStates::add).also { it.bridge = hostBridge }
        host.host(port = 0, addresses = { emptyList() })
        val waiting = hostStates.poll(5, TimeUnit.SECONDS) as NetState.Waiting
        val guest = NetLink({ me.copy(name = "guest", options = guestOptions) }, guestStates::add).also { it.bridge = guestBridge }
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
        connected(hostCore, guestCore, guestOptions = listOf("region" to "PAL")) { host, _, hostStates, guestStates ->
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
            // The options that differed go with it, for the message.
            assertEquals(listOf(OptionDiff("region", "PAL", "NTSC")), desync.optionDiffs)
            assertEquals(listOf("region"), desync.differed)
        }
    }

    @Test
    fun anOptionChangedDuringAGameIsComparedAgainOnBothSides() {
        connected(FakeBridge(), FakeBridge(), guestOptions = listOf("region" to "NTSC")) { host, guest, hostStates, guestStates ->
            host.play()
            assertEquals(emptyList<OptionDiff>(), next<NetState.Playing>(hostStates).optionDiffs)
            next<NetState.Playing>(guestStates)
            // The guest changes one: a second Options, during the game.
            guest.updateOptions(listOf("region" to "PAL"))
            val onHost = until<NetState.Playing>(hostStates) { it.optionDiffs.isNotEmpty() }
            assertEquals(listOf(OptionDiff("region", "NTSC", "PAL")), onHost.optionDiffs)
            assertEquals(listOf(OptionDiff("region", "PAL", "NTSC")), until<NetState.Playing>(guestStates) { it.optionDiffs.isNotEmpty() }.optionDiffs)
            // Back to the same value: the warning goes on both sides, the key stays for a desync.
            guest.updateOptions(listOf("region" to "NTSC"))
            val again = until<NetState.Playing>(hostStates) { it.optionDiffs.isEmpty() }
            assertEquals(listOf("region"), again.differed)
            assertEquals(listOf("region"), until<NetState.Playing>(guestStates) { it.optionDiffs.isEmpty() }.differed)
        }
    }

    @Test
    fun anOptionChangedBeforeTheGameUpdatesTheWarning() {
        connected(FakeBridge(), FakeBridge(), guestOptions = listOf("region" to "PAL")) { host, _, hostStates, _ ->
            host.updateOptions(listOf("region" to "PAL"))
            val s = until<NetState.Connected>(hostStates) { it.optionDiffs.isEmpty() }
            assertEquals(emptyList<OptionDiff>(), s.optionDiffs)
            // A game starting now counts nothing as having differed.
            host.play()
            assertEquals(emptyList<String>(), next<NetState.Playing>(hostStates).differed)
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

    /** The next state of type [T] that passes [ok], skipping others; fails after 5 s without one. */
    private inline fun <reified T : NetState> until(q: LinkedBlockingQueue<NetState>, ok: (T) -> Boolean): T {
        val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5)
        while (System.nanoTime() < deadline) {
            val s = q.poll(100, TimeUnit.MILLISECONDS) ?: continue
            if (s is T && ok(s)) return s
            if (s is NetState.Failed) throw AssertionError("failed: ${s.failure}")
        }
        throw AssertionError("no ${T::class.simpleName} like that")
    }

    /** The next state of type [T], skipping others (Connecting); fails after 5 s. */
    private inline fun <reified T : NetState> next(q: LinkedBlockingQueue<NetState>): T {
        while (true) {
            val s = q.poll(5, TimeUnit.SECONDS) ?: throw AssertionError("no ${T::class.simpleName}")
            if (s is T) return s
            if (s is NetState.Failed) throw AssertionError("failed: ${s.failure}")
        }
    }
}
