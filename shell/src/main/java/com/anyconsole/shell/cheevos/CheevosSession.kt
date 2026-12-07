package com.anyconsole.shell.cheevos

import android.os.Handler
import android.os.Looper
import android.os.RemoteException
import android.util.Log
import com.anyconsole.core.ICore
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * As conquistas de um jogo aberto: busca os pedidos e avisos do core a cada
 * [POLL_MS], faz os pedidos HTTP no lugar dele e devolve as respostas. Os
 * avisos chegam em [onEvent] na main thread.
 */
class CheevosSession(private val core: ICore, private val onEvent: (Cheevos.Event) -> Unit) {

    private val poller = Executors.newSingleThreadScheduledExecutor { Thread(it, "cheevos-poll") }
    private val net = Executors.newFixedThreadPool(2) { Thread(it, "cheevos-net") }
    private val main = Handler(Looper.getMainLooper())

    /** O core identificou o jogo e está acompanhando as conquistas. */
    @Volatile
    var active = false
        private set

    fun start() {
        poller.scheduleWithFixedDelay(::poll, 0, POLL_MS, TimeUnit.MILLISECONDS)
    }

    private fun poll() {
        val json = try {
            core.pollCheevos()
        } catch (e: RemoteException) {
            stop()
            return
        } catch (e: RuntimeException) {
            Log.w(TAG, "pollCheevos", e)
            return
        }
        val poll = Cheevos.parsePoll(json) ?: return
        active = poll.active
        for (r in poll.requests) {
            net.execute {
                val (status, body) = Cheevos.http(r.url, r.post, r.type)
                try {
                    core.answerCheevos(r.id, status, body)
                } catch (e: RemoteException) {
                    Log.w(TAG, "answerCheevos", e)
                } catch (e: RuntimeException) {
                    Log.w(TAG, "answerCheevos", e)
                }
            }
        }
        for (e in poll.events) main.post { onEvent(e) }
    }

    /** As conquistas do jogo agora (bloqueia: chamar fora da main thread). */
    fun list(): Cheevos.Achievements? = try {
        Cheevos.parseList(core.getCheevos())
    } catch (e: RemoteException) {
        null
    } catch (e: RuntimeException) {
        null
    }

    fun stop() {
        poller.shutdownNow()
        // Os pedidos já saindo terminam (um desbloqueio a caminho chega no servidor).
        net.shutdown()
    }

    private companion object {
        const val TAG = "CheevosSession"
        const val POLL_MS = 250L
    }
}
