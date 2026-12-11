package com.anyconsole.shell.netplay

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

class NetLinesTest {

    @Test
    fun aDatagramIsTheBytesTheWindowsSideReads() {
        // The same bytes are checked in runtime/winhost/src/padlink.rs.
        val d = NetDatagram(0x0102030405060708L, 5, listOf("I 1 2 3", "C 60 9"))
        val want = byteArrayOf(0x41, 0x43, 0x55, 0x31, 1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0, 5) +
            "I 1 2 3\nC 60 9".toByteArray()
        assertArrayEquals(want, d.encode())
        assertEquals(d, NetDatagram.decode(want))
        assertEquals(NetDatagram(9L, 0, emptyList()), NetDatagram.decode(NetDatagram(9L, 0, emptyList()).encode()))
    }

    @Test
    fun anythingElseIsNotADatagram() {
        assertNull(NetDatagram.decode(ByteArray(3)))
        assertNull(NetDatagram.decode(ByteArray(20)))
        val bad = NetDatagram(1L, 0, listOf("x")).encode().also { it[0] = 0 }
        assertNull(NetDatagram.decode(bad))
    }

    @Test
    fun theInboxHandsEachLineOnOnceAndInOrder() {
        val inbox = Inbox()
        assertEquals("", inbox.accept(2, listOf("c")))
        assertEquals("a\nb\nc\n", inbox.accept(0, listOf("a", "b")))
        // Repeats (the next datagram, or TCP behind it) are dropped.
        assertEquals("", inbox.accept(0, listOf("a", "b", "c")))
        assertEquals("d\n", inbox.accept(1, listOf("b", "c", "d")))
    }

    @Test
    fun theOutboxRepeatsTheNewestLinesThatFit() {
        val out = Outbox()
        assertEquals(0 to emptyList<String>(), out.newest())
        assertEquals(0 to "a\nb\n", out.add(listOf("a", "b")))
        assertEquals(2 to "c\n", out.add(listOf("c")))
        assertEquals(0 to listOf("a", "b", "c"), out.newest())
        repeat(100) { out.add(listOf("I 1 $it 0 0 0 0 0 0 0")) }
        val (first, lines) = out.newest()
        assertEquals(NetDatagram.MAX_LINES, lines.size)
        assertEquals("I 1 99 0 0 0 0 0 0 0", lines.last())
        assertEquals(103 - NetDatagram.MAX_LINES, first)
        assertTrue(NetDatagram(0, first, lines).encode().size <= NetDatagram.HEADER + NetDatagram.MAX_TEXT)
    }

    /**
     * A bad Wi-Fi: a third of the datagrams lost, the rest out of order, and TCP late. The
     * core still gets every line once, in order, and mostly from UDP, without waiting for TCP.
     */
    @Test
    fun linesSurviveALossyLink() {
        val rnd = Random(7)
        val out = Outbox()
        val inbox = Inbox()
        val got = StringBuilder()
        val sent = ArrayList<String>()
        val tcpLate = ArrayDeque<Pair<Int, String>>()
        var heldByTcp = 0
        val inFlight = ArrayList<NetDatagram>()
        for (frame in 0 until 600) {
            val line = "I 1 $frame ${rnd.nextInt(16)} 0 0 0 0 0 0"
            sent.add(line)
            tcpLate.addLast(out.add(listOf(line)))
            if (rnd.nextInt(3) != 0) out.newest().let { (f, l) -> inFlight.add(NetDatagram(1, f, l)) }
            // Up to two datagrams arrive each frame, in any order.
            inFlight.shuffle(rnd)
            repeat(minOf(2, inFlight.size)) {
                val d = inFlight.removeAt(0)
                got.append(inbox.accept(d.first, d.lines))
            }
            // TCP brings everything, but 20 frames late.
            if (tcpLate.size > 20) {
                val (f, text) = tcpLate.removeFirst()
                val before = got.length
                got.append(inbox.accept(f, text.split('\n').filter { it.isNotEmpty() }))
                if (got.length > before) heldByTcp++
            }
        }
        while (tcpLate.isNotEmpty()) tcpLate.removeFirst().let { (f, t) -> got.append(inbox.accept(f, t.split('\n').filter { it.isNotEmpty() })) }
        assertEquals(sent.joinToString("") { "$it\n" }, got.toString())
        assertTrue("TCP had to fill in $heldByTcp times", heldByTcp < 30)
    }
}
