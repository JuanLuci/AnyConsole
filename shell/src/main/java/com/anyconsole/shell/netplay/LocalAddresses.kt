package com.anyconsole.shell.netplay

import java.net.Inet4Address
import java.net.NetworkInterface

/** An address of this device another one can reach: on Tailscale (from anywhere) or the local network. */
data class LocalAddress(val ip: String, val tailscale: Boolean)

object LocalAddresses {
    /** The host's port when none is given. */
    const val DEFAULT_PORT = 55435

    /** This device's IPv4 addresses that are up, Tailscale first. */
    fun list(): List<LocalAddress> = runCatching {
        NetworkInterface.getNetworkInterfaces().toList()
            .filter { it.isUp && !it.isLoopback }
            .flatMap { it.inetAddresses.toList() }
            .filterIsInstance<Inet4Address>()
            .mapNotNull { a -> a.hostAddress?.let { LocalAddress(it, isTailscale(it)) } }
            .distinct()
            .sortedByDescending { it.tailscale }
    }.getOrDefault(emptyList())

    /** Tailscale hands out 100.64.0.0/10 (the carrier-grade NAT range). */
    fun isTailscale(ip: String): Boolean {
        val parts = ip.split('.').mapNotNull { it.toIntOrNull() }
        return parts.size == 4 && parts[0] == 100 && parts[1] in 64..127
    }

    /** "1.2.3.4" or "1.2.3.4:5000" typed by the player: host and port, or null if empty or the port is wrong. */
    fun parseTarget(text: String, defaultPort: Int = DEFAULT_PORT): Pair<String, Int>? {
        val t = text.trim()
        if (t.isEmpty()) return null
        val colon = t.lastIndexOf(':')
        if (colon < 0) return t to defaultPort
        val port = t.substring(colon + 1).toIntOrNull()?.takeIf { it in 1..65535 } ?: return null
        val host = t.substring(0, colon).trim()
        return if (host.isEmpty()) null else host to port
    }
}
