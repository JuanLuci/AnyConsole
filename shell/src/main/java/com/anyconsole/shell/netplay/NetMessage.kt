package com.anyconsole.shell.netplay

import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException

/**
 * What two AnyConsoles say to each other over TCP: a tag byte, then the fields.
 * For now the connection check only: who each one is ([Hello]) and the
 * round trip ([Ping], [Pong]). Playing together adds its own messages later.
 */
sealed interface NetMessage {
    /** First thing each side sends: protocol, core, game and a name to show. */
    data class Hello(val protocol: Int, val core: String, val game: String, val name: String) : NetMessage

    /** [n] counts the pings; [t] is the sender's clock (nanoseconds), echoed back in the [Pong]. */
    data class Ping(val n: Int, val t: Long) : NetMessage
    data class Pong(val n: Int, val t: Long) : NetMessage

    companion object {
        /** Bumped whenever the messages change: two different versions refuse each other. */
        const val PROTOCOL = 1

        private const val HELLO: Byte = 1
        private const val PING: Byte = 2
        private const val PONG: Byte = 3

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
            }
            out.flush()
        }

        /** The next message; EOFException when the other side closed. */
        fun read(input: DataInputStream): NetMessage = when (val tag = input.readByte()) {
            HELLO -> Hello(input.readInt(), input.readUTF(), input.readUTF(), input.readUTF())
            PING -> Ping(input.readInt(), input.readLong())
            PONG -> Pong(input.readInt(), input.readLong())
            else -> throw IOException("unknown message $tag")
        }

        private const val MAX_NAME = 64
    }
}
