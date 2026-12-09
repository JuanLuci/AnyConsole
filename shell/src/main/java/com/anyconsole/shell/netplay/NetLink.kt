package com.anyconsole.shell.netplay

import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.EOFException
import java.io.IOException
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketTimeoutException
import kotlin.concurrent.thread

/** Where the connection with the other AnyConsole stands. */
sealed interface NetState {
    data object Idle : NetState

    /** Hosting: waiting for someone on [port], reachable at [addresses]. */
    data class Waiting(val addresses: List<LocalAddress>, val port: Int) : NetState
    data class Connecting(val target: String) : NetState

    /** Talking to [peer]; [pingMs] is the last round trip, null until the first. */
    data class Connected(val peer: String, val pingMs: Int?) : NetState

    /** The other side has another core, game or app version. */
    data class Refused(val reason: Mismatch, val peer: String) : NetState
    data class Failed(val message: String) : NetState

    /** The other side left or stopped answering. */
    data object Closed : NetState
}

/**
 * One connection to another AnyConsole, over plain TCP (the same Wi-Fi, or
 * Tailscale from anywhere): both say who they are, refuse if the core or the
 * game differ, then ping each other every second. Everything runs on its own
 * threads; [onState] is called from them. [close] ends it without a report.
 *
 * [me] is asked on the connection thread (the game's fingerprint reads the file).
 */
class NetLink(private val me: () -> NetIdentity, private val onState: (NetState) -> Unit) {
    @Volatile private var closed = false
    @Volatile private var server: ServerSocket? = null
    @Volatile private var socket: Socket? = null

    /** Waits for one guest on [port] (0 picks a free one, for the tests). */
    fun host(port: Int = LocalAddresses.DEFAULT_PORT, addresses: () -> List<LocalAddress> = LocalAddresses::list) =
        start("netplay-host") {
            val s = ServerSocket()
            server = s
            s.reuseAddress = true
            s.bind(InetSocketAddress(port))
            report(NetState.Waiting(addresses(), s.localPort))
            val peer = s.accept()
            s.close()
            talk(peer)
        }

    fun join(host: String, port: Int = LocalAddresses.DEFAULT_PORT) = start("netplay-join") {
        report(NetState.Connecting("$host:$port"))
        val peer = Socket()
        socket = peer
        peer.connect(InetSocketAddress(host, port), CONNECT_TIMEOUT_MS)
        talk(peer)
    }

    fun close() {
        closed = true
        runCatching { server?.close() }
        runCatching { socket?.close() }
    }

    private fun report(s: NetState) {
        if (!closed) onState(s)
    }

    private fun start(name: String, body: () -> Unit) {
        thread(name = name, isDaemon = true) {
            try {
                body()
            } catch (_: EOFException) {
                report(NetState.Closed)
            } catch (_: SocketTimeoutException) {
                report(NetState.Closed)
            } catch (e: Exception) {
                report(NetState.Failed(e.message ?: e.javaClass.simpleName))
            } finally {
                close()
            }
        }
    }

    private fun talk(peer: Socket) {
        socket = peer
        peer.tcpNoDelay = true
        peer.soTimeout = READ_TIMEOUT_MS
        val input = DataInputStream(BufferedInputStream(peer.getInputStream()))
        val output = DataOutputStream(BufferedOutputStream(peer.getOutputStream()))
        fun send(m: NetMessage) = synchronized(output) { NetMessage.write(output, m) }

        val mine = me()
        send(mine.hello())
        val hello = NetMessage.read(input) as? NetMessage.Hello ?: throw IOException("no hello")
        // Each side checks on its own, so both see why.
        mine.mismatch(hello)?.let {
            report(NetState.Refused(it, hello.name))
            return
        }
        report(NetState.Connected(hello.name, null))
        thread(name = "netplay-ping", isDaemon = true) {
            var n = 0
            try {
                while (!closed && !peer.isClosed) {
                    send(NetMessage.Ping(n++, System.nanoTime()))
                    Thread.sleep(PING_EVERY_MS)
                }
            } catch (_: Exception) {
                // The reading side reports how it ended.
            }
        }
        while (!closed) {
            when (val m = NetMessage.read(input)) {
                is NetMessage.Ping -> send(NetMessage.Pong(m.n, m.t))
                is NetMessage.Pong -> {
                    val ms = ((System.nanoTime() - m.t) / 1_000_000).toInt().coerceAtLeast(0)
                    report(NetState.Connected(hello.name, ms))
                }
                is NetMessage.Hello -> Unit
            }
        }
    }

    companion object {
        const val CONNECT_TIMEOUT_MS = 8_000
        /** Nothing heard for this long (pings come every second): the other side is gone. */
        const val READ_TIMEOUT_MS = 5_000
        const val PING_EVERY_MS = 1_000L
    }
}
