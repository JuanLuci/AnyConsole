package com.anyconsole.shell.netplay.stream

class GuestInput(
    private val hostPortsInUse: () -> Set<Int>,
    private val maxPorts: Int = 4,
    private val timeoutMs: Long = 2000L
) {
    private var assignedPort: Int? = null
    private var lastInputMs: Long = 0L
    private var lastPacketActive: Boolean = false

    fun onGuestInput(input: StreamPacket.Input, nowMs: Long): StreamPacket.Input? {
        val port = assignedPort ?: assignPort(input.port) ?: return null
        
        assignedPort = port
        lastInputMs = nowMs
        lastPacketActive = isPacketActive(input)
        
        return input.copy(port = port)
    }

    fun tick(nowMs: Long): StreamPacket.Input? {
        val port = assignedPort ?: return null
        
        if (lastPacketActive && nowMs - lastInputMs >= timeoutMs) {
            lastPacketActive = false
            return StreamPacket.Input(
                port = port,
                bits = 0,
                lx = 0f, ly = 0f, rx = 0f, ry = 0f, l2 = 0f, r2 = 0f,
                pointerX = 0f, pointerY = 0f, pointerFlags = 0
            )
        }
        return null
    }

    fun disconnect() {
        assignedPort = null
        lastPacketActive = false
    }

    /** The guest is gone: a neutral pad for the port it had (so nothing stays held down), then forgets it. */
    fun release(): StreamPacket.Input? {
        val port = assignedPort ?: return null
        disconnect()
        return StreamPacket.Input(port, 0, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0)
    }

    private fun assignPort(preferredPort: Int): Int? {
        val inUse = hostPortsInUse()
        if (preferredPort in 0 until maxPorts && !inUse.contains(preferredPort)) {
            return preferredPort
        }
        for (i in 0 until maxPorts) {
            if (!inUse.contains(i)) {
                return i
            }
        }
        return null
    }

    private fun isPacketActive(input: StreamPacket.Input): Boolean {
        return input.bits != 0 ||
                input.lx != 0f || input.ly != 0f ||
                input.rx != 0f || input.ry != 0f ||
                input.l2 != 0f || input.r2 != 0f ||
                input.pointerFlags != 0
    }
}
