package com.anyconsole.shell.debug

import android.app.Activity
import android.app.Instrumentation
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.PixelFormat
import android.media.ImageReader
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.util.Log
import com.anyconsole.core.ICore
import com.anyconsole.core.InputChannel
import com.anyconsole.shell.CoreInfo
import com.anyconsole.shell.CoreRegistry
import com.anyconsole.shell.game.SaveStates
import com.anyconsole.shell.library.CoreMatch
import com.anyconsole.core.pkg.CorePackage
import com.anyconsole.shell.store.CoreStore
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/**
 * Roda um jogo sem tela e sem som, pra testes automáticos (só em debug).
 *
 * Faz o papel do shell: acha o core, conecta, entrega a ROM e o canal de
 * input, e põe um ImageReader no lugar da Surface da tela. Conta os frames
 * que chegam, aplica um roteiro de botões e salva os frames pedidos em PNG.
 * Nada aparece na tela do aparelho e o core roda com áudio desligado, então
 * dá pra testar com o celular bloqueado no bolso.
 *
 *     adb shell am instrument -w -r \
 *       -e rom headless/roms/teste.gba -e frames 300 \
 *       -e input "60:+B,120:-B" -e dump "59,119,299" -e out teste \
 *       com.anyconsole/com.anyconsole.shell.debug.HeadlessRunner
 *
 * Argumentos (todos opcionais menos rom):
 * - rom: caminho relativo a files/ (ou absoluto, se o app puder ler);
 * - core: "pacote/serviço" ou "runtime/<id>/<console>" pra core baixado (padrão: escolhido pela extensão, como na biblioteca);
 * - install: pacote de core (versão GitHub) pra instalar antes: .zip nos arquivos do app ou endereço do catalog.json;
 * - frames: quantos frames rodar (padrão 300);
 * - input: "frame:+BOTÃO" / "frame:-BOTÃO" separados por vírgula; botões como
 *   em ICore (A, B, X, Y, UP, DOWN, LEFT, RIGHT, L1, R1, L2, R2, L3, R3,
 *   START, SELECT);
 * - dump: frames a salvar, separados por vírgula (o último sempre é salvo);
 * - out: subpasta de files/headless/ pros PNGs (padrão "run");
 * - ref: PNG de referência (relativo a files/) comparado ao último frame;
 * - tolerance: diferença aceita por canal na comparação (padrão 8);
 * - throttle: "on" roda em velocidade real (padrão "off", o mais rápido possível);
 * - options: opções do core, "chave=valor|chave=valor".
 *
 * O resultado sai no bundle final do am instrument (chaves "summary",
 * "frames", "mismatch") e em files/headless/<out>/summary.txt.
 */
class HeadlessRunner : Instrumentation() {

    private lateinit var args: Bundle

    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        args = arguments ?: Bundle()
        start()
    }

    override fun onStart() {
        super.onStart()
        val result = Bundle()
        val code = try {
            run(targetContext, result)
            Activity.RESULT_OK
        } catch (t: Throwable) {
            Log.e(TAG, "headless falhou", t)
            result.putString("error", t.toString())
            result.putString(REPORT_KEY_STREAMRESULT, "ERRO: $t\n")
            Activity.RESULT_CANCELED
        }
        finish(code, result)
    }

    private fun run(context: Context, result: Bundle) {
        val romArg = requireNotNull(args.getString("rom")) { "falta -e rom" }
        val rom = File(romArg).let { if (it.isAbsolute) it else File(context.filesDir, romArg) }
        require(rom.isFile) { "ROM não encontrada: $rom" }
        val totalFrames = args.getString("frames")?.toInt() ?: 300
        val events = parseInput(args.getString("input").orEmpty())
        val dumps = args.getString("dump").orEmpty().split(',').mapNotNull { it.trim().toIntOrNull() }.toSet() +
            (totalFrames - 1)
        val outDir = File(context.filesDir, "headless/" + (args.getString("out") ?: "run")).apply {
            deleteRecursively()
            mkdirs()
        }

        // Pacote de core (versão GitHub) pra instalar antes: um .zip nos arquivos
        // do app ou o endereço de um catálogo (instala todos os cores dele).
        args.getString("install")?.let { install(context, it) }

        val core = pickCore(context, rom.name)
        log("core ${core.id} pra ${rom.name}, $totalFrames frames")

        // Conecta no core.
        val connected = CountDownLatch(1)
        var binder: ICore? = null
        val connection = object : ServiceConnection {
            override fun onServiceConnected(name: ComponentName?, service: IBinder?) {
                binder = ICore.Stub.asInterface(service)
                connected.countDown()
            }

            override fun onServiceDisconnected(name: ComponentName?) {
                Log.w(TAG, "core desconectou")
            }
        }
        val intent = Intent(ICore.ACTION).setComponent(core.component)
        check(context.bindService(intent, connection, Context.BIND_AUTO_CREATE)) { "bindService recusou ${core.id}" }
        try {
            check(connected.await(10, TimeUnit.SECONDS)) { "core não conectou em 10 s" }
            val c = binder!!
            val version = c.apiVersion
            check(version >= 2) { "core com API $version não aceita modo sem som (precisa de 2)" }
            core.runtimeId?.let { c.setOption(ICore.OPTION_RUNTIME_CORE, it) }
            c.setOption(ICore.OPTION_AUDIO, "off")
            c.setOption(ICore.OPTION_CAPTURE, "on")
            c.setOption(ICore.OPTION_THROTTLE, args.getString("throttle") ?: "off")
            c.setOption(ICore.OPTION_ROM_NAME, rom.name)
            args.getString("options")?.split('|')?.filter { '=' in it }?.forEach {
                c.setOption(it.substringBefore('='), it.substringAfter('='))
            }

            val input = checkNotNull(InputChannel.create()) { "não consegui criar o canal de input" }
            input.fileDescriptor().use { c.setInputChannel(it) }
            // -e extra "a.bin,b.bin": outros arquivos do jogo, na mesma pasta da ROM.
            val extras = args.getString("extra").orEmpty().split(',').map { it.trim() }.filter { it.isNotEmpty() }
            if (extras.isNotEmpty()) check(version >= 3) { "core com API $version não aceita arquivos extras (precisa de 3)" }
            for (name in extras) {
                val f = File(rom.parentFile, name)
                require(f.isFile) { "arquivo extra não encontrado: $f" }
                ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY).use { c.addFile(name, it) }
            }
            ParcelFileDescriptor.open(rom, ParcelFileDescriptor.MODE_READ_ONLY).use { c.loadGame(it) }

            // -e state "120:save,300:load": save state como o menu do jogo faz.
            val stateSteps = args.getString("state").orEmpty().split(',').map { it.trim() }.filter { ':' in it }
                .associate { it.substringBefore(':').toInt() to it.substringAfter(':') }
            val stateThread = java.util.concurrent.Executors.newSingleThreadExecutor()
            val stateFile = File(context.filesDir, "headless/state.bin").also { it.parentFile?.mkdirs() }
            lateinit var captureSurface: android.view.Surface

            val frames = AtomicInteger(0)
            val done = CountDownLatch(1)
            // Quando cada frame chegou, pra achar travadas (intervalos longos).
            val arrivals = LongArray(totalFrames + 1)
            var buttons = 0
            var last: Bitmap? = null
            val thread = HandlerThread("headless-frames").apply { start() }
            // Tamanho nominal: em modo captura o core ajusta o buffer ao frame.
            val reader = ImageReader.newInstance(256, 256, PixelFormat.RGBX_8888, 4)
            reader.setOnImageAvailableListener({ r ->
                val image = r.acquireNextImage() ?: return@setOnImageAvailableListener
                image.use {
                    val n = frames.getAndIncrement()
                    if (n <= totalFrames) arrivals[n] = SystemClock.elapsedRealtime()
                    stateSteps[n]?.let { step ->
                        // Noutra thread: o core espera esta fila andar pra soltar a Surface.
                        stateThread.execute {
                            val t0 = SystemClock.elapsedRealtime()
                            c.setSurface(null)
                            log("setSurface(null) no frame $n: ${SystemClock.elapsedRealtime() - t0} ms")
                            when (step) {
                                // Fica num arquivo, pra outra corrida carregar (como reabrir o app).
                                "save" -> {
                                    val ok = SaveStates.writeState(c, version, stateFile)
                                    log("estado salvo no frame $n: ${if (ok) stateFile.length() else "falhou"} bytes")
                                }
                                "load" -> if (stateFile.isFile) {
                                    log("estado carregado no frame $n: ${SaveStates.readState(c, version, stateFile)}")
                                }
                                else -> log("só pausa no frame $n")
                            }
                            c.setSurface(captureSurface)
                            log("passo $step no frame $n: ${SystemClock.elapsedRealtime() - t0} ms no total")
                        }
                    }
                    events[n]?.let { change ->
                        buttons = change(buttons)
                        input.write(0, buttons, 0f, 0f, 0f, 0f, 0f, 0f)
                    }
                    if (n in dumps || n == totalFrames - 1) {
                        val bmp = toBitmap(it)
                        File(outDir, "f%05d.png".format(n)).outputStream().use { o ->
                            bmp.compress(Bitmap.CompressFormat.PNG, 100, o)
                        }
                        if (n == totalFrames - 1) last = bmp
                    }
                    if (n == totalFrames - 1) done.countDown()
                }
            }, Handler(thread.looper))

            val started = SystemClock.elapsedRealtime()
            captureSurface = reader.surface
            c.setSurface(reader.surface)
            val ok = done.await(30L + totalFrames / 20, TimeUnit.SECONDS)
            val elapsed = SystemClock.elapsedRealtime() - started
            c.setSurface(null)
            reader.close()
            thread.quitSafely()
            input.close()

            val count = frames.get()
            val fps = if (elapsed > 0) count * 1000.0 / elapsed else 0.0
            val summary = StringBuilder()
                .append("core=${core.id}\nrom=${rom.name}\nframes=$count/$totalFrames\n")
                .append("tempo=${elapsed} ms (%.1f fps)\n".format(fps))
            last?.let { summary.append("ultimo=${it.width}x${it.height}\n") }
            args.getString("ref")?.let { refPath ->
                val ref = BitmapFactory.decodeFile(File(context.filesDir, refPath).path)
                val tolerance = args.getString("tolerance")?.toInt() ?: 8
                val diff = if (ref == null || last == null) -1 else countDiff(last!!, ref, tolerance)
                summary.append("diferencas_ref=$diff\n")
                result.putInt("mismatch", diff)
            }
            if (!ok) summary.append("TIMEOUT: só chegaram $count frames\n")
            // Os maiores intervalos entre frames (travadas).
            (1 until minOf(count, totalFrames)).map { it to arrivals[it] - arrivals[it - 1] }
                .sortedByDescending { it.second }.take(6)
                .forEach { (n, ms) -> summary.append("intervalo antes do frame $n: $ms ms\n") }
            // Opções que o core declarou (API 5), pra conferir o menu de opções sem tela.
            if (version >= 5) File(outDir, "options.json").writeText(c.options)
            File(outDir, "summary.txt").writeText(summary.toString())
            result.putInt("frames", count)
            result.putString("summary", summary.toString())
            result.putString(REPORT_KEY_STREAMRESULT, summary.toString())
            check(ok) { "timeout: $count de $totalFrames frames" }
        } finally {
            context.unbindService(connection)
        }
    }

    private fun install(context: Context, what: String) {
        if (what.startsWith("http://") || what.startsWith("https://") || what.startsWith("file:")) {
            val catalog = CoreStore.fetchCatalog(what)
            for (e in catalog.cores) {
                val m = CoreStore.install(context, e, what)
                log("instalado ${m.id} ${m.version} (catálogo)")
            }
            return
        }
        val zip = File(what).let { if (it.isAbsolute) it else File(context.filesDir, what) }
        val m = CorePackage.install(zip, CoreStore.coresDir(context))
        log("instalado ${m.id} ${m.version} de ${zip.name}")
    }

    private fun pickCore(context: Context, fileName: String): CoreInfo {
        val cores = CoreRegistry.query(context)
        args.getString("core")?.let { id ->
            return cores.firstOrNull { it.id == id || it.packageName == id } ?: error("core $id não instalado")
        }
        return CoreMatch.candidates(fileName, cores).firstOrNull()
            ?: error("nenhum core abre $fileName (instalados: ${cores.joinToString { it.id }})")
    }

    private fun parseInput(script: String): Map<Int, (Int) -> Int> {
        val byFrame = mutableMapOf<Int, MutableList<Pair<Boolean, Int>>>()
        for (item in script.split(',').map { it.trim() }.filter { it.isNotEmpty() }) {
            val frame = item.substringBefore(':').toInt()
            val action = item.substringAfter(':')
            val press = !action.startsWith('-')
            val name = action.trimStart('+', '-').uppercase()
            val bit = BUTTONS[name] ?: error("botão desconhecido: $name")
            byFrame.getOrPut(frame) { mutableListOf() }.add(press to bit)
        }
        return byFrame.mapValues { (_, changes) ->
            { b: Int -> changes.fold(b) { acc, (press, bit) -> if (press) acc or bit else acc and bit.inv() } }
        }
    }

    private fun toBitmap(image: android.media.Image): Bitmap {
        val plane = image.planes[0]
        val stridePx = plane.rowStride / plane.pixelStride
        val full = Bitmap.createBitmap(stridePx, image.height, Bitmap.Config.ARGB_8888)
        full.copyPixelsFromBuffer(plane.buffer)
        return if (stridePx == image.width) full else Bitmap.createBitmap(full, 0, 0, image.width, image.height)
    }

    /**
     * Pixels que diferem mais que [tolerance] em algum canal. A tolerância
     * cobre a conversão de cor do core (ex.: 15 bits -> RGB565 -> 8 bits).
     */
    private fun countDiff(a: Bitmap, b: Bitmap, tolerance: Int): Int {
        if (a.width != b.width || a.height != b.height) return a.width * a.height
        var diff = 0
        for (y in 0 until a.height) for (x in 0 until a.width) {
            val p = a.getPixel(x, y)
            val q = b.getPixel(x, y)
            val far = (0..2).any { ch -> kotlin.math.abs((p shr (ch * 8) and 0xFF) - (q shr (ch * 8) and 0xFF)) > tolerance }
            if (far) diff++
        }
        return diff
    }

    private fun log(msg: String) {
        Log.i(TAG, msg)
        sendStatus(0, Bundle().apply { putString(REPORT_KEY_STREAMRESULT, msg + "\n") })
    }

    private companion object {
        const val TAG = "AnyConsoleHeadless"
        val BUTTONS = mapOf(
            "UP" to ICore.BUTTON_UP, "DOWN" to ICore.BUTTON_DOWN, "LEFT" to ICore.BUTTON_LEFT,
            "RIGHT" to ICore.BUTTON_RIGHT, "A" to ICore.BUTTON_A, "B" to ICore.BUTTON_B,
            "X" to ICore.BUTTON_X, "Y" to ICore.BUTTON_Y, "L1" to ICore.BUTTON_L1, "R1" to ICore.BUTTON_R1,
            "L2" to ICore.BUTTON_L2, "R2" to ICore.BUTTON_R2, "L3" to ICore.BUTTON_L3, "R3" to ICore.BUTTON_R3,
            "START" to ICore.BUTTON_START, "SELECT" to ICore.BUTTON_SELECT,
        )
    }
}
