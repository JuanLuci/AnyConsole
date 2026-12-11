package com.anyconsole.shell.netplay

import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException

/**
 * What two AnyConsoles say to each other over TCP: a tag byte, then the fields (the pads also go by UDP, see [NetDatagram]).
 * Who each one is ([Hello]) and the round trip ([Ping], [Pong]) for the connection
 * check; then, playing together, the game's starting state ([Begin]), the
 * pads and fingerprints the cores exchange ([Lines]) and the end ([End]).
 */
sealed interface NetMessage {
    /** First thing each side sends: protocol, core, game and a name to show. */
    data class Hello(val protocol: Int, val core: String, val game: String, val name: String) : NetMessage

    /** [n] counts the pings; [t] is the sender's clock (nanoseconds), echoed back in the [Pong]. */
    data class Ping(val n: Int, val t: Long) : NetMessage
    data class Pong(val n: Int, val t: Long) : NetMessage

    /**
     * The host starts the game together: its state at that moment, which the guest
     * loads before starting its own session. [players], [inputDelay] and [window]
     * are the same on both sides (see ICore.netplayStart). [token] marks this game's UDP
     * datagrams (see [NetDatagram]).
     */
    class Begin(val players: Int, val inputDelay: Int, val window: Int, val token: Long, val state: ByteArray) : NetMessage {
        override fun equals(other: Any?) = other is Begin && players == other.players && inputDelay == other.inputDelay &&
            window == other.window && token == other.token && state.contentEquals(other.state)

        override fun hashCode() = (((players * 31 + inputDelay) * 31 + window) * 31 + token.hashCode()) * 31 + state.contentHashCode()
        override fun toString() = "Begin(players=$players, inputDelay=$inputDelay, window=$window, token=$token, state=${state.size} bytes)"
    }

    /**
     * Lines from one core for the other (ICore.netplayPull / netplayPush): pads and state
     * fingerprints. [first] is the number of the first line (see [Outbox]): the same lines
     * also travel by UDP, and the other side keeps whichever copy comes first.
     */
    data class Lines(val first: Int, val text: String) : NetMessage

    /** Whoever sends it stopped playing; the connection stays. */
    data object End : NetMessage

    companion object {
        /** Bumped whenever the messages change: two different versions refuse each other. */
        const val PROTOCOL = 3

        /** A light console's state, the most [Begin] carries (a bigger one isn't for rollback). */
        const val MAX_STATE = 48 shl 20
        private const val MAX_LINES = 256 shl 10

        private const val HELLO: Byte = 1
        private const val PING: Byte = 2
        private const val PONG: Byte = 3
        private const val BEGIN: Byte = 4
        private const val LINES: Byte = 5
        private const val END: Byte = 6

        fun write(out: DataOutputStream, m: NetMessage) {
            when (m) {
                is Hello -> {
                    out.writeByte(HELLO.toInt())
                    out.writeInt(m.protocol)
                    out.writeUTF(m.core)
                    out.writeUTF(m.game)
                    out.writeUTF(m.name.take(MAX_NAME))
                }
                is Ping -> {
                    out.writeByte(PING.toInt())
                    out.writeInt(m.n)
                    out.writeLong(m.t)
                }
                is Pong -> {
                    out.writeByte(PONG.toInt())
                    out.writeInt(m.n)
                    out.writeLong(m.t)
                }
                is Begin -> {
                    out.writeByte(BEGIN.toInt())
                    out.writeInt(m.players)
                    out.writeInt(m.inputDelay)
                    out.writeInt(m.window)
                    out.writeLong(m.token)
                    out.writeInt(m.state.size)
                    out.write(m.state)
                }
                is Lines -> {
                    val bytes = m.text.toByteArray(Charsets.UTF_8)
                    out.writeByte(LINES.toInt())
                    out.writeInt(m.first)
                    out.writeInt(bytes.size)
                    out.write(bytes)
                }
                End -> out.writeByte(END.toInt())
            }
            out.flush()
        }

        /** The next message; EOFException when the other side closed. */
        fun read(input: DataInputStream): NetMessage = when (val tag = input.readByte()) {
            HELLO -> Hello(input.readInt(), input.readUTF(), input.readUTF(), input.readUTF())
            PING -> Ping(input.readInt(), input.readLong())
            PONG -> Pong(input.readInt(), input.readLong())
            BEGIN -> {
                val players = input.readInt()
                val inputDelay = input.readInt()
                val window = input.readInt()
                val token = input.readLong()
                val size = input.readInt()
                if (size < 0 || size > MAX_STATE) throw IOException("state of $size bytes")
                Begin(players, inputDelay, window, token, ByteArray(size).also { input.readFully(it) })
            }
            LINES -> {
                val first = input.readInt()
                val size = input.readInt()
                if (first < 0 || size < 0 || size > MAX_LINES) throw IOException("lines of $size bytes")
                Lines(first, String(ByteArray(size).also { input.readFully(it) }, Charsets.UTF_8))
            }
            END -> End
            else -> throw IOException("unknown message $tag")
        }

        private const val MAX_NAME = 64
    }
}
