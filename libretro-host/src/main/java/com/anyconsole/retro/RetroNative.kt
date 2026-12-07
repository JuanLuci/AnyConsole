// SPDX-License-Identifier: MIT
package com.anyconsole.retro

import android.view.Surface

/** Ponte JNI pro adaptador em Rust (runtime/retro). Uma sessão por processo. */
internal object RetroNative {
    init {
        System.loadLibrary("anyconsole_retro")
    }

    /** Carrega o core (`lib`, nome do .so no APK) e a ROM. O fd é duplicado. */
    @JvmStatic external fun load(lib: String, systemDir: String, saveDir: String, cacheDir: String, romFd: Int): Boolean

    /** Arquivo extra do próximo [load] (trilha de .cue, disco de .m3u). O fd é duplicado. */
    /** Motivo do último [load] que falhou (null se deu certo). */
    @JvmStatic external fun lastError(): String?

    @JvmStatic external fun addFile(name: String, fd: Int): Boolean

    /** null pausa a emulação e o áudio (e grava o save de bateria). */
    @JvmStatic external fun setSurface(surface: Surface?)

    /** fd da região de input do shell. O fd é duplicado. */
    @JvmStatic external fun setInputChannel(fd: Int): Boolean

    @JvmStatic external fun saveState(): ByteArray?

    @JvmStatic external fun loadState(state: ByteArray): Boolean

    /** Opção do shell ou variável do core; vale a partir do próximo load. */
    @JvmStatic external fun setOption(key: String, value: String)

    @JvmStatic external fun unload()

    /** Reinicia o jogo (retro_reset). False se não há jogo ou o core não exporta. */
    @JvmStatic external fun reset(): Boolean

    /** Variáveis que o core declarou, em JSON (ver ICore.getOptions). */
    @JvmStatic external fun getOptions(): String

    /** Contadores da sessão em JSON (ver ICore.getStats). */
    @JvmStatic external fun getStats(): String

    /** Vibração da porta (ver ICore.getRumble). */
    @JvmStatic external fun getRumble(port: Int): Int

    /** Discos do jogo em JSON (ver ICore.getDiscs). */
    @JvmStatic external fun getDiscs(): String

    @JvmStatic external fun setDisc(index: Int): Boolean

    /** Trapaças ligadas, uma por linha (ver ICore.setCheats). */
    @JvmStatic external fun setCheats(codes: String): Boolean

    /** Conquistas: pedidos e eventos (ver ICore.pollCheevos). */
    @JvmStatic external fun pollCheevos(): String

    /** Resposta HTTP de um pedido das conquistas (ver ICore.answerCheevos). */
    @JvmStatic external fun answerCheevos(id: Int, status: Int, body: ByteArray)

    /** Lista das conquistas do jogo (ver ICore.getCheevos). */
    @JvmStatic external fun getCheevos(): String
}
