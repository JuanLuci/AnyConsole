package com.anyconsole.shell.netplay

import java.nio.ByteBuffer

/**
 * The pad lines of a game together, numbered so they can travel two ways at once.
 *
 * Every line the core sends (`I` pads, `C` fingerprints) gets a sequence number. It goes
 * over the TCP connection, which always delivers it but stops everything behind a lost
 * packet until it is sent again (300 ms or more on Windows), and in a UDP datagram that
 * repeats the newest lines ([NetDatagram]), so one lost datagram costs nothing: the next
 * one carries the same lines. The other side keeps whichever copy comes first ([Inbox]).
 * The same wire format is in `runtime/winhost/src/padlink.rs`.
 */
class Outbox {
    private var next = 0
    private val recent = ArrayDeque<String>()

    /** Numbers [lines] (non-empty, without '\n'); returns the first number and the text for TCP. */
    fun add(lines: List<String>): Pair<Int, String> {
        val first = next
        for (line in lines) {
            recent.addLast(line)
            if (recent.size > NetDatagram.MAX_LINES) recent.removeFirst()
        }
        next += lines.size
        return first to lines.joinToString("") { "$it\n" }
    }

    /** The newest lines that fit in one datagram: the number of the first and the lines. */
    fun newest(): Pair<Int, List<String>> {
        var bytes = 0
        var take = 0
        for (line in recent.asReversed()) {
            val size = line.toByteArray(Charsets.UTF_8).size + 1
            if (take > 0 && bytes + size > NetDatagram.MAX_TEXT) break
            bytes += size
            take++
        }
        return (next - take) to recent.toList().takeLast(take)
    }
}

/**
 * Lines from the other side, from TCP and UDP, put back in order: each one is handed on once,
 * after every line before it. Lines that come early wait (at most [MAX_WAITING]).
 */
class Inbox {
    private var expected = 0
    private val waiting = sortedMapOf<Int, String>()

    /** Lines numbered from [first]; returns the text that can go to the core now ("" if none). */
    fun accept(first: Int, lines: List<String>): String {
        lines.forEachIndexed { i, line ->
            val n = first + i
            if (n >= expected && line.isNotEmpty()) waiting.putIfAbsent(n, line)
        }
        val out = StringBuilder()
        while (true) {
            val line = waiting.remove(expected) ?: break
            out.append(line).append('\n')
            expected++
        }
        while (waiting.size > MAX_WAITING) waiting.remove(waiting.lastKey())
        return out.toString()
    }

    companion object {
        const val MAX_WAITING = 8192
    }
}

/** A UDP datagram of pad lines: magic, the session's token, the first line's number, the lines. */
data class NetDatagram(val token: Long, val first: Int, val lines: List<String>) {
    fun encode(): ByteArray {
        val text = lines.joinToString("\n").toByteArray(Charsets.UTF_8)
        return ByteBuffer.allocate(HEADER + text.size).putInt(MAGIC).putLong(token).putInt(first).put(text).array()
    }

    companion object {
        const val MAGIC = 0x41435531 // "ACU1"
        const val HEADER = 16

        /** The most lines and text bytes one datagram repeats (well under a 1500-byte packet). */
        const val MAX_LINES = 32
        const val MAX_TEXT = 1100

        /** Null for anything that isn't one of ours. */
        fun decode(bytes: ByteArray, length: Int = bytes.size): NetDatagram? {
            if (length < HEADER || length > HEADER + MAX_TEXT + 512) return null
            val b = ByteBuffer.wrap(bytes, 0, length)
            if (b.int != MAGIC) return null
            val token = b.long
            val first = b.int
            if (first < 0) return null
            val text = String(bytes, HEADER, length - HEADER, Charsets.UTF_8)
            return NetDatagram(token, first, if (text.isEmpty()) emptyList() else text.split('\n'))
        }
    }
}
