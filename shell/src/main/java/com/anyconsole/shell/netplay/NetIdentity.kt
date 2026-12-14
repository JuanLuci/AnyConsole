package com.anyconsole.shell.netplay

import java.security.MessageDigest

/**
 * Who this side is, to check before playing together: the same core (and its
 * version) and the same game file. [name] is only shown to the other side.
 * [options] are the core's options in effect (key and value, ICore.getOptions): the
 * other side compares them with its own and warns about the ones that differ.
 */
data class NetIdentity(
    val core: String,
    val game: String,
    val name: String,
    val options: List<Pair<String, String>> = emptyList(),
) {

    /** Why [other] can't play with this side, or null if it can. */
    fun mismatch(other: NetMessage.Hello): Mismatch? = when {
        other.protocol != NetMessage.PROTOCOL -> Mismatch.PROTOCOL
        other.core != core -> Mismatch.CORE
        other.game != game -> Mismatch.GAME
        else -> null
    }

    fun hello() = NetMessage.Hello(NetMessage.PROTOCOL, core, game, name)
}

enum class Mismatch { PROTOCOL, CORE, GAME }

/**
 * A game file's fingerprint without reading all of it (Wii images are
 * gigabytes): its size and the first and last [CHUNK] bytes, through SHA-256.
 */
object GameFingerprint {
    const val CHUNK = 1 shl 20

    /** [read] (offset, length) gives the bytes there, or null if it can't. */
    fun of(size: Long, read: (Long, Int) -> ByteArray?): String {
        val sha = MessageDigest.getInstance("SHA-256")
        sha.update(size.toString().toByteArray())
        sha.update(read(0, minOf(size, CHUNK.toLong()).toInt()) ?: ByteArray(0))
        if (size > CHUNK) {
            val tail = minOf(size - CHUNK, CHUNK.toLong()).toInt()
            sha.update(read(size - tail, tail) ?: ByteArray(0))
        }
        return sha.digest().joinToString("") { "%02x".format(it) }
    }
}
