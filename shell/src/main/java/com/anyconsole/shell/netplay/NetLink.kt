package com.anyconsole.shell.netplay

import android.util.Log
import com.anyconsole.shell.errors.Failure
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.EOFException
import java.io.IOException
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketAddress
import java.net.SocketTimeoutException
import kotlin.concurrent.thread
import kotlin.random.Random

/** Where the connection with the other AnyConsole stands. */
sealed interface NetState {
    data object Idle : NetState

    /** Hosting: waiting for someone on [port], reachable at [addresses]. */
    data class Waiting(val addresses: List<LocalAddress>, val port: Int) : NetState
    data class Connecting(val target: String) : NetState

    /**
     * Talking to [peer]; [pingMs] is the last round trip, null until the first. [optionDiffs]: the
     * core options that differ on the two devices now, a warning before playing.
     */
    data class Connected(val peer: String, val pingMs: Int?, val optionDiffs: List<OptionDiff> = emptyList()) : NetState

    /** Playing together with [peer]. [desyncFrame] is set if the two games stopped agreeing. */
    data class Playing(
        val peer: String,
        val pingMs: Int?,
        val desyncFrame: Int? = null,
        /** The worst of the recent pings: a spike the median hides. */
        val worstMs: Int? = null,
        /** The core options that differ on the two devices now (either side may change one during the game). */
        val optionDiffs: List<OptionDiff> = emptyList(),
        /**
         * The keys of every option that differed at some point in this game, even if changed back
         * since (the games may have drifted apart meanwhile): the likely reason for a desync.
         */
        val differed: List<String> = emptyList(),
    ) : NetState

    /** The other side has another core, game or app version. */
    data class Refused(val reason: Mismatch, val peer: String) : NetState

    /** This core can't play online (no rollback in it, or it can't save states). */
    data object Unsupported : NetState
    data class Failed(val failure: Failure) : NetState

    /** The other side left or stopped answering. */
    data object Closed : NetState
}

/**
 * What [NetLink] needs from the core to play together (see ICore.netplayStart and
 * the lines of netplayPull / netplayPush). Called from the link's threads, never
 * the main one; each call may block on the binder.
 */
interface PlayBridge {
    /** Host: starts the session on this core and returns the state it started from, or null if the core can't. */
    fun startHost(players: Int, inputDelay: Int, window: Int): ByteArray?

    /** Guest: starts as the other player from the host's [state]. False if the core can't. */
    fun startGuest(players: Int, inputDelay: Int, window: Int, state: ByteArray): Boolean

    /** Lines from the other device's core. */
    fun push(lines: String)

    /** What this core has to say since the last call; "" if nothing. */
    fun pull(): String

    /** Ends the session; the game goes on by itself. */
    fun stop()
}

/**
 * One connection to another AnyConsole, over TCP (the same Wi-Fi, or
 * Tailscale from anywhere): both say who they are, refuse if the core or the
 * game differ, warn if the core options differ (again whenever one changes, see [updateOptions]),
 * then ping each other every second. Once connected the host can
 * [play]: the games start from the host's state and the two cores trade pads
 * through this link (see [PlayBridge]). Everything runs on its own threads;
 * [onState] is called from them. [close] ends it without a report.
 *
 * The pads go both over TCP and in UDP datagrams on the same port number (see [Outbox]):
 * a packet lost on Wi-Fi holds TCP up for 300 ms or more, while the next datagram already
 * repeats what the lost one had. Without UDP (a firewall) the game still runs on TCP alone.
 *
 * [me] is asked on the connection thread (the game's fingerprint reads the file).
 */
class NetLink(private val me: () -> NetIdentity, private val onState: (NetState) -> Unit) {
    /** Set before [host] / [join]; without it the link only checks the connection. */
    var bridge: PlayBridge? = null

    @Volatile private var closed = false
    @Volatile private var server: ServerSocket? = null
    @Volatile private var socket: Socket? = null
    @Volatile private var output: DataOutputStream? = null
    @Volatile private var peerName = ""
    @Volatile private var optionDiffs = emptyList<OptionDiff>()
    @Volatile private var differed = emptyList<String>()

    /** Both sides' core options, and what is compared, under [optionsLock]. */
    private val optionsLock = Any()
    private var myOptions = emptyList<Pair<String, String>>()

    /** The other side's options; null until it introduced itself. */
    private var theirOptions: List<Pair<String, String>>? = null

    /** Counts [updateOptions]: one during the introductions makes [me]'s options old. */
    private var optionUpdates = 0

    /** This side's Options went out after its Hello: a change can follow them now. */
    private var optionsSent = false
    @Volatile private var lastPing: Int? = null
    private val recentPings = ArrayDeque<Int>()
    @Volatile private var playing = false
    @Volatile private var desyncFrame: Int? = null
    @Volatile private var cantPlay = false

    /** The pads' UDP socket (null if it couldn't open: TCP only) and where its datagrams go. */
    @Volatile private var udp: DatagramSocket? = null
    @Volatile private var udpPeer: SocketAddress? = null
    @Volatile private var hosting = false

    /** Marks this game's datagrams: the host draws it, the guest gets it in [NetMessage.Begin]. */
    @Volatile private var token = 0L
    private var outbox = Outbox()
    private var inbox = Inbox()
    private val inboxLock = Any()

    /** Waits for one guest on [port] (0 picks a free one, for the tests). */
    fun host(port: Int = LocalAddresses.DEFAULT_PORT, addresses: () -> List<LocalAddress> = LocalAddresses::list) =
        start("netplay-host") {
            val s = ServerSocket()
            server = s
            s.reuseAddress = true
            s.bind(InetSocketAddress(port))
            hosting = true
            // The same number for UDP; the guest's address comes with its first datagram.
            udp = runCatching { DatagramSocket(s.localPort) }.getOrNull()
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
        udp = runCatching { DatagramSocket() }.getOrNull()
        udpPeer = InetSocketAddress(peer.inetAddress, peer.port)
        talk(peer)
    }

    /**
     * Host, once connected: starts the game together. The core writes its state, it goes to
     * the guest, and from then on the cores trade pads through here. Delay and window are
     * the same on both sides (the guest gets them with the state).
     */
    fun play(inputDelay: Int = measuredDelay(), window: Int = DEFAULT_WINDOW) {
        val b = bridge ?: return
        if (playing || output == null) return
        cantPlay = false
        thread(name = "netplay-start", isDaemon = true) {
            try {
                val state = b.startHost(PLAYERS, inputDelay, window)
                if (state == null || state.size > NetMessage.MAX_STATE) {
                    if (state != null) b.stop()
                    refuse()
                    return@thread
                }
                newLines(Random.nextLong())
                // Before the guest can answer: its first pads must not find this side "not playing".
                playing = true
                send(NetMessage.Begin(PLAYERS, inputDelay, window, token, state))
                pump(b)
            } catch (e: Exception) {
                if (!closed) report(failed(e))
                close()
            }
        }
    }

    /**
     * Playing: every two seconds, the longest time each step took in that span ("pull" asking the
     * core for pads, "send" writing to the socket, "push" handing the other side's pads to the
     * core, "gap" between two messages read). Tells a slow core call from a slow link when the
     * other side's pads arrive late. Called from the link's threads.
     */
    var onTimings: ((String) -> Unit)? = null

    private val timings = Timings()

    private class Timings {
        private var pullMs = 0L
        private var sendMs = 0L
        private var pushMs = 0L
        private var gapMs = 0L
        private var lastRead = 0L
        private var reportAt = 0L

        @Synchronized fun pull(ms: Long) { pullMs = maxOf(pullMs, ms) }
        @Synchronized fun send(ms: Long) { sendMs = maxOf(sendMs, ms) }
        @Synchronized fun push(ms: Long) { pushMs = maxOf(pushMs, ms) }

        @Synchronized fun read(nowMs: Long) {
            if (lastRead != 0L) gapMs = maxOf(gapMs, nowMs - lastRead)
            lastRead = nowMs
        }

        /** The text for the last span if it is time, and the counters start over. */
        @Synchronized fun due(nowMs: Long): String? {
            if (reportAt == 0L) reportAt = nowMs + TIMINGS_EVERY_MS
            if (nowMs < reportAt) return null
            reportAt = nowMs + TIMINGS_EVERY_MS
            val text = "net link: pull ${pullMs} ms, send ${sendMs} ms, push ${pushMs} ms, maior intervalo entre mensagens lidas ${gapMs} ms"
            pullMs = 0; sendMs = 0; pushMs = 0; gapMs = 0
            return text
        }
    }

    private fun nowMs() = System.nanoTime() / 1_000_000

    /**
     * This side's core options changed: [options] are every key and value as the core reports
     * them after the change. The other side gets the whole list again and both compare again
     * (matching again clears the warning). Any thread: the socket is written on one of the link's.
     */
    fun updateOptions(options: List<Pair<String, String>>) {
        synchronized(optionsLock) {
            myOptions = options
            optionUpdates++
            // Before the introductions are out, they carry the newest.
            if (!optionsSent) return
        }
        thread(name = "netplay-options", isDaemon = true) {
            try {
                // Under the lock: two quick changes go out in order, the newest last.
                synchronized(optionsLock) { send(NetMessage.Options(myOptions)) }
            } catch (_: Exception) {
                // The reading side reports how the connection ended.
                return@thread
            }
            // Before the other side's options are in, the introductions report it.
            if (compareOptions()) report(current())
        }
    }

    /**
     * Compares both sides' options again; during a game, the keys that differ are kept. False
     * while the other side's options are unknown.
     */
    private fun compareOptions(): Boolean = synchronized(optionsLock) {
        val theirs = theirOptions ?: return false
        optionDiffs = OptionDiff.between(myOptions, theirs)
        if (playing) differed = OptionDiff.keysSoFar(differed, optionDiffs)
        true
    }

    /** Stops playing (the other side is told); the connection stays. */
    fun stopPlaying() {
        if (!playing) return
        runCatching { send(NetMessage.End) }
        endPlay()
        report(current())
    }

    fun close() {
        closed = true
        if (playing) endPlay()
        runCatching { server?.close() }
        runCatching { socket?.close() }
        runCatching { udp?.close() }
    }

    private fun report(s: NetState) {
        if (!closed) onState(s)
    }

    private fun failed(e: Exception): NetState {
        Log.w(TAG, "Online play failed", e)
        return NetState.Failed(Failure.of(e))
    }

    private fun send(m: NetMessage) {
        val out = output ?: throw IOException("not connected")
        synchronized(out) { NetMessage.write(out, m) }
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
                report(failed(e))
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
        output = DataOutputStream(BufferedOutputStream(peer.getOutputStream()))

        val updates = synchronized(optionsLock) { optionUpdates }
        val mine = me()
        send(mine.hello())
        synchronized(optionsLock) {
            // Changed while [me] was asked: those are newer.
            if (optionUpdates == updates) myOptions = mine.options
            send(NetMessage.Options(myOptions))
            optionsSent = true
        }
        val hello = NetMessage.read(input) as? NetMessage.Hello ?: throw IOException("no hello")
        // Each side checks on its own, so both see why. Before anything else is read: an older
        // version sends no options.
        mine.mismatch(hello)?.let {
            report(NetState.Refused(it, hello.name))
            return
        }
        val theirs = NetMessage.read(input) as? NetMessage.Options ?: throw IOException("no options")
        synchronized(optionsLock) { theirOptions = theirs.options }
        compareOptions()
        peerName = hello.name
        report(NetState.Connected(hello.name, null, optionDiffs))
        udp?.let { listen(it) }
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
            val message = NetMessage.read(input)
            if (playing) timings.read(nowMs())
            when (val m = message) {
                is NetMessage.Ping -> send(NetMessage.Pong(m.n, m.t))
                is NetMessage.Pong -> {
                    val rtt = ((System.nanoTime() - m.t) / 1_000_000).toInt().coerceAtLeast(0)
                    lastPing = rtt
                    synchronized(recentPings) {
                        recentPings.addLast(rtt)
                        if (recentPings.size > PING_SAMPLES) recentPings.removeFirst()
                    }
                    report(current())
                }
                is NetMessage.Hello -> Unit
                // The other side changed an option: compare again.
                is NetMessage.Options -> {
                    synchronized(optionsLock) { theirOptions = m.options }
                    compareOptions()
                    report(current())
                }
                is NetMessage.Begin -> onBegin(m)
                is NetMessage.Lines -> if (playing) deliver(m.first, m.text.split('\n').filter { it.isNotEmpty() })
                NetMessage.End -> if (playing) {
                    endPlay()
                    report(current())
                }
            }
        }
    }

    /** The delay for the pings heard so far (the median, so one Wi-Fi spike doesn't set it); the default before any. */
    private fun measuredDelay(): Int = delayForPing(medianPing())

    private fun medianPing(): Int? = synchronized(recentPings) { recentPings.sorted().let { it.getOrNull(it.size / 2) } }

    private fun current(): NetState = when {
        playing -> NetState.Playing(
            peerName, lastPing, desyncFrame, synchronized(recentPings) { recentPings.maxOrNull() }, optionDiffs, differed,
        )
        cantPlay -> NetState.Unsupported
        else -> NetState.Connected(peerName, lastPing, optionDiffs)
    }

    /** Playing was refused (by this core or the other): stays on screen until the next try, not until the next ping. */
    private fun refuse() {
        cantPlay = true
        report(NetState.Unsupported)
    }

    /** The host started: this side's core takes the host's state and plays as the other player. */
    private fun onBegin(m: NetMessage.Begin) {
        val b = bridge
        if (b == null || playing || !b.startGuest(m.players, m.inputDelay, m.window, m.state)) {
            runCatching { send(NetMessage.End) }
            refuse()
            return
        }
        cantPlay = false
        newLines(m.token)
        pump(b)
    }

    /**
     * A game starts: the lines are numbered from 0 again, datagrams of another game don't count,
     * and so don't options that differed in another game.
     */
    private fun newLines(t: Long) {
        synchronized(inboxLock) {
            token = t
            outbox = Outbox()
            inbox = Inbox()
        }
        // What differs from now on counts for this game, starting with what differs already.
        synchronized(optionsLock) { differed = optionDiffs.map { it.key } }
    }

    /** Lines from the other side (by TCP or UDP): to the core in order, each once. */
    private fun deliver(first: Int, lines: List<String>) {
        synchronized(inboxLock) {
            val text = inbox.accept(first, lines)
            if (text.isEmpty()) return
            val t0 = nowMs()
            bridge?.push(text)
            timings.push(nowMs() - t0)
        }
    }

    /** Reads the pads' datagrams until the link closes. The host learns the guest's address from them. */
    private fun listen(socket: DatagramSocket) = thread(name = "netplay-udp", isDaemon = true) {
        val buf = ByteArray(4096)
        val packet = DatagramPacket(buf, buf.size)
        try {
            socket.soTimeout = 1000
            while (!closed) {
                packet.length = buf.size
                try {
                    socket.receive(packet)
                } catch (_: SocketTimeoutException) {
                    continue
                }
                val d = NetDatagram.decode(buf, packet.length) ?: continue
                if (!playing || d.token != token) continue
                if (hosting) udpPeer = packet.socketAddress
                timings.read(nowMs())
                deliver(d.first, d.lines)
            }
        } catch (_: Exception) {
            // Closed: TCP reports how the connection ended.
        }
    }

    /** The newest lines in one datagram, once the other side's address is known. Pump thread only. */
    private fun sendDatagram() {
        val socket = udp ?: return
        val to = udpPeer ?: return
        val (first, lines) = outbox.newest()
        val bytes = NetDatagram(token, first, lines).encode()
        runCatching { socket.send(DatagramPacket(bytes, bytes.size, to)) }
    }

    /** Playing: carries what the core says to the other side until it ends. */
    private fun pump(b: PlayBridge) {
        playing = true
        desyncFrame = null
        report(current())
        thread(name = "netplay-pump", isDaemon = true) {
            try {
                // The guest's first datagram tells the host where to send its own.
                sendDatagram()
                while (playing && !closed) {
                    val t0 = nowMs()
                    val text = b.pull()
                    timings.pull(nowMs() - t0)
                    if (text.isNotEmpty()) forward(text)
                    timings.due(nowMs())?.let { onTimings?.invoke(it) }
                    Thread.sleep(PUMP_EVERY_MS)
                }
            } catch (_: Exception) {
                // The reading side reports how the connection ended.
            }
        }
    }

    /** Pads and fingerprints go to the other side (TCP and UDP); a `D <frame>` line is for the user here. */
    private fun forward(text: String) {
        val wire = ArrayList<String>()
        for (line in text.lineSequence()) {
            when {
                line.startsWith("D ") -> {
                    desyncFrame = line.substring(2).trim().toIntOrNull() ?: 0
                    report(current())
                }
                line.isNotEmpty() -> wire.add(line)
            }
        }
        if (wire.isNotEmpty()) {
            val t0 = nowMs()
            val (first, chunk) = outbox.add(wire)
            sendDatagram()
            send(NetMessage.Lines(first, chunk))
            timings.send(nowMs() - t0)
        }
    }

    private fun endPlay() {
        if (!playing) return
        playing = false
        runCatching { bridge?.stop() }
    }

    companion object {
        private const val TAG = "NetLink"

        const val CONNECT_TIMEOUT_MS = 8_000

        /** Nothing heard for this long (pings come every second): the other side is gone. */
        const val READ_TIMEOUT_MS = 5_000
        const val PING_EVERY_MS = 1_000L
        private const val TIMINGS_EVERY_MS = 2_000L

        /** How often the pump asks the core for pads to send (a binder call each). */
        const val PUMP_EVERY_MS = 3L

        /** Two devices for now. */
        const val PLAYERS = 2

        /** Frames between a press and it counting: hides about 3 frames of latency. */
        const val DEFAULT_INPUT_DELAY = 2

        /** Most frames the game runs on guessed pads before waiting for the other side. */
        const val DEFAULT_WINDOW = 8

        const val MAX_AUTO_DELAY = 3
        private const val PING_SAMPLES = 9
        private const val FRAME_MS = 1000.0 / 60

        /**
         * Frames of input delay that cover the one-way trip of [rttMs] (half the round trip), at
         * least one and at most [MAX_AUTO_DELAY]: a pad that arrives in time needs no rollback,
         * and a rollback on a phone costs about two frames of time. No ping yet: the default.
         */
        fun delayForPing(rttMs: Int?): Int {
            if (rttMs == null) return DEFAULT_INPUT_DELAY
            return Math.ceil(rttMs / 2.0 / FRAME_MS).toInt().coerceIn(1, MAX_AUTO_DELAY)
        }

        /**
         * How the link feels while playing, from the last ping and the worst of the recent ones:
         * good is what rollback hides, poor is what shows as stalls. Null until the first ping.
         */
        fun linkQuality(pingMs: Int?, worstMs: Int?): LinkQuality? {
            if (pingMs == null) return null
            val worst = maxOf(pingMs, worstMs ?: pingMs)
            return when {
                pingMs > POOR_PING_MS || worst > POOR_SPIKE_MS -> LinkQuality.Poor
                pingMs > GOOD_PING_MS || worst > GOOD_SPIKE_MS -> LinkQuality.Fair
                else -> LinkQuality.Good
            }
        }

        private const val GOOD_PING_MS = 40
        private const val GOOD_SPIKE_MS = 80
        private const val POOR_PING_MS = 100
        private const val POOR_SPIKE_MS = 200
    }
}

enum class LinkQuality { Good, Fair, Poor }
