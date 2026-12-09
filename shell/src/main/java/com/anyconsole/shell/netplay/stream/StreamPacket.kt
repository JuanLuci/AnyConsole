package com.anyconsole.shell.netplay.stream

import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException

const val STREAM_PROTOCOL_VERSION = 1

sealed class StreamPacket {
    data class Hello(val version: Int) : StreamPacket()
    
    data class Video(val seq: Int, val ptsUs: Long, val isKeyframe: Boolean, val data: ByteArray) : StreamPacket() {
        override fun equals(other: Any?): Boolean {
            if (this === other) return true
            if (other !is Video) return false
            return seq == other.seq && ptsUs == other.ptsUs && isKeyframe == other.isKeyframe && data.contentEquals(other.data)
        }
        override fun hashCode(): Int = 31 * (31 * (31 * seq + ptsUs.hashCode()) + isKeyframe.hashCode()) + data.contentHashCode()
    }
    
    data class Audio(val ptsUs: Long, val data: ByteArray) : StreamPacket() {
        override fun equals(other: Any?): Boolean {
            if (this === other) return true
            if (other !is Audio) return false
            return ptsUs == other.ptsUs && data.contentEquals(other.data)
        }
        override fun hashCode(): Int = 31 * ptsUs.hashCode() + data.contentHashCode()
    }
    
    data object KeyframeRequest : StreamPacket()

    /**
     * Right after the [Hello], host to guest: the picture's size, the sound's sample rate in Hz
     * (0: no sound; always 16-bit stereo) and the console the game is for (which on-screen
     * controller the guest shows).
     */
    data class Config(val width: Int, val height: Int, val sampleRate: Int, val console: String) : StreamPacket()

    data class Input(
        val port: Int, val bits: Int,
        val lx: Float, val ly: Float, val rx: Float, val ry: Float, val l2: Float, val r2: Float,
        val pointerX: Float, val pointerY: Float, val pointerFlags: Int
    ) : StreamPacket()

    companion object {
        fun read(input: DataInputStream): StreamPacket {
            return when (val type = input.readByte().toInt()) {
                0 -> Hello(input.readInt())
                1 -> {
                    val seq = input.readInt()
                    val ptsUs = input.readLong()
                    val isKeyframe = input.readBoolean()
                    val len = input.readInt()
                    if (len < 0 || len > 5 * 1024 * 1024) throw IOException("Video packet too large: $len")
                    val data = ByteArray(len)
                    input.readFully(data)
                    Video(seq, ptsUs, isKeyframe, data)
                }
                2 -> {
                    val ptsUs = input.readLong()
                    val len = input.readInt()
                    if (len < 0 || len > 1024 * 1024) throw IOException("Audio packet too large: $len")
                    val data = ByteArray(len)
                    input.readFully(data)
                    Audio(ptsUs, data)
                }
                3 -> KeyframeRequest
                4 -> Input(
                    input.readInt(), input.readInt(),
                    input.readFloat(), input.readFloat(), input.readFloat(), input.readFloat(),
                    input.readFloat(), input.readFloat(),
                    input.readFloat(), input.readFloat(), input.readInt()
                )
                5 -> Config(input.readInt(), input.readInt(), input.readInt(), input.readUTF())
                else -> throw IOException("Unknown packet type: $type")
            }
        }

        fun write(packet: StreamPacket, output: DataOutputStream) {
            when (packet) {
                is Hello -> {
                    output.writeByte(0)
                    output.writeInt(packet.version)
                }
                is Video -> {
                    output.writeByte(1)
                    output.writeInt(packet.seq)
                    output.writeLong(packet.ptsUs)
                    output.writeBoolean(packet.isKeyframe)
                    output.writeInt(packet.data.size)
                    output.write(packet.data)
                }
                is Audio -> {
                    output.writeByte(2)
                    output.writeLong(packet.ptsUs)
                    output.writeInt(packet.data.size)
                    output.write(packet.data)
                }
                is KeyframeRequest -> {
                    output.writeByte(3)
                }
                is Input -> {
                    output.writeByte(4)
                    output.writeInt(packet.port)
                    output.writeInt(packet.bits)
                    output.writeFloat(packet.lx)
                    output.writeFloat(packet.ly)
                    output.writeFloat(packet.rx)
                    output.writeFloat(packet.ry)
                    output.writeFloat(packet.l2)
                    output.writeFloat(packet.r2)
                    output.writeFloat(packet.pointerX)
                    output.writeFloat(packet.pointerY)
                    output.writeInt(packet.pointerFlags)
                }
                is Config -> {
                    output.writeByte(5)
                    output.writeInt(packet.width)
                    output.writeInt(packet.height)
                    output.writeInt(packet.sampleRate)
                    output.writeUTF(packet.console.take(64))
                }
            }
        }
    }
}
