// SPDX-License-Identifier: MPL-2.0
package com.anyconsole.retro

import android.view.Surface

/** JNI bridge to the Rust adapter (runtime/retro). One session per process. */
internal object RetroNative {
    init {
        System.loadLibrary("anyconsole_retro")
    }

    /** Loads the core (`lib`, name of the .so in the APK) and the ROM. The fd is duplicated. */
    @JvmStatic external fun load(lib: String, systemDir: String, saveDir: String, cacheDir: String, romFd: Int): Boolean

    /** Extra file for the next [load] (track of a .cue, disc of a .m3u). The fd is duplicated. */
    /** Reason the last [load] failed (null if it succeeded). */
    @JvmStatic external fun lastError(): String?

    @JvmStatic external fun addFile(name: String, fd: Int): Boolean

    /** null pauses emulation and audio (and writes the battery save). */
    @JvmStatic external fun setSurface(surface: Surface?)

    /** fd of the shell's input region. The fd is duplicated. */
    @JvmStatic external fun setInputChannel(fd: Int): Boolean

    /** The game's state written to [fd] (kept open: the caller closes it). */
    @JvmStatic external fun saveStateTo(fd: Int): Boolean

    /** The game's state read from [fd] (kept open: the caller closes it). */
    @JvmStatic external fun loadStateFrom(fd: Int): Boolean

    /** Shell option or core variable; applies from the next load on. */
    @JvmStatic external fun setOption(key: String, value: String)

    @JvmStatic external fun unload()

    /** Restarts the game (retro_reset). False if there is no game or the core does not export it. */
    @JvmStatic external fun reset(): Boolean

    /** Variables the core declared, in JSON (see ICore.getOptions). */
    @JvmStatic external fun getOptions(): String

    /** Session counters in JSON (see ICore.getStats). */
    @JvmStatic external fun getStats(): String

    /** The port's rumble (see ICore.getRumble). */
    @JvmStatic external fun getRumble(port: Int): Int

    /** The game's discs in JSON (see ICore.getDiscs). */
    @JvmStatic external fun getDiscs(): String

    @JvmStatic external fun setDisc(index: Int): Boolean

    /** Enabled cheats, one per line (see ICore.setCheats). */
    @JvmStatic external fun setCheats(codes: String): Boolean

    /** Achievements: requests and events (see ICore.pollCheevos). */
    @JvmStatic external fun pollCheevos(): String

    /** HTTP response to an achievements request (see ICore.answerCheevos). */
    @JvmStatic external fun answerCheevos(id: Int, status: Int, body: ByteArray)

    /** List of the game's achievements (see ICore.getCheevos). */
    @JvmStatic external fun getCheevos(): String

    /** Online play (see ICore.netplayStart). The fd is duplicated. */
    @JvmStatic external fun netplayStart(players: Int, local: Int, inputDelay: Int, window: Int, fd: Int, sendState: Boolean): Boolean

    @JvmStatic external fun netplayStop()

    /** Lines from the other device (see ICore.netplayPush). */
    @JvmStatic external fun netplayPush(lines: String)

    /** Lines for the other device and the shell (see ICore.netplayPull). */
    @JvmStatic external fun netplayPull(): String

    /** The game's sound for a stream (see ICore.streamAudioStart). */
    @JvmStatic external fun streamAudioStart(): Int

    @JvmStatic external fun streamAudioStop()

    @JvmStatic external fun streamAudioPull(): ByteArray
}
