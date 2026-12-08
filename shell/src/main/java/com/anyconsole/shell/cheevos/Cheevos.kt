package com.anyconsole.shell.cheevos

import android.content.Context
import android.util.Log
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * RetroAchievements. The core identifies the game and tracks the memory (rcheevos
 * in the runtime); the shell keeps the account, makes the HTTP requests on the core's
 * behalf (it has no network) and shows the notices. See ICore.pollCheevos.
 */
object Cheevos {

    private const val TAG = "Cheevos"
    const val SITE = "https://retroachievements.org"
    private const val LOGIN_URL = "$SITE/dorequest.php"
    /** Client name for the server (nothing about the user). */
    const val USER_AGENT = "AnyConsole/1.0 rcheevos/12.5.0"
    private const val TIMEOUT_MS = 30_000

    /**
     * RetroAchievements console id (rc_consoles.h) from the shell's console
     * and the game's extension; 0 if there are no achievements for it (the core
     * tries by extension).
     */
    fun consoleId(console: String?, ext: String?): Int {
        val e = ext.orEmpty().lowercase()
        return when (console.orEmpty().lowercase()) {
            "nes" -> if (e == "fds") 81 else 7
            "snes" -> 3
            "gb" -> if (e == "gbc") 6 else 4
            "gbc" -> 6
            "gba" -> 5
            "nds" -> 18
            "3ds" -> 62
            "n64" -> 2
            "gc" -> 16
            "wii" -> 19
            "vb" -> 28
            "pokemini" -> 24
            "md" -> if (e == "32x") 10 else 1
            "sms" -> if (e == "sg") 33 else 11
            "gg" -> 15
            "segacd" -> 9
            "saturn" -> 39
            "dc" -> 40
            "ps1", "psx" -> 12
            "ps2" -> 21
            "psp" -> 41
            "pce" -> if (e in DISC_EXTENSIONS) 76 else 8
            "pcfx" -> 49
            "a2600" -> 25
            "a7800" -> 51
            "lynx" -> 13
            "jaguar" -> if (e in DISC_EXTENSIONS) 77 else 17
            "ngp" -> 14
            "ws" -> 53
            "coleco" -> 44
            "neocd" -> 56
            "arcade" -> 27
            "dos" -> 26
            else -> 0
        }
    }

    private val DISC_EXTENSIONS = setOf("cue", "chd", "ccd", "iso", "m3u", "pbp", "cdi", "gdi")

    /** An HTTP request from the core. */
    data class Request(val id: Int, val url: String, val post: String, val type: String)

    /** A notice from the core (ICore.pollCheevos, "kind" in [Kind]). */
    data class Event(
        val kind: Int,
        val id: Long,
        val title: String,
        val description: String,
        val points: Int,
        val badge: String,
        val extra: String,
    )

    object Kind {
        const val UNLOCKED = 1
        const val LB_STARTED = 2
        const val LB_FAILED = 3
        const val LB_SUBMITTED = 4
        const val COMPLETED = 5
        const val GAME_LOADED = 6
        const val LOAD_FAILED = 7
        const val SERVER_ERROR = 8
        const val DISCONNECTED = 9
        const val RECONNECTED = 10
        const val PROGRESS = 11
        const val CHALLENGE_SHOW = 12
        const val CHALLENGE_HIDE = 13
    }

    data class Poll(val active: Boolean, val requests: List<Request>, val events: List<Event>)

    /** Reads the pollCheevos response; null if the core has no achievements. */
    fun parsePoll(json: String?): Poll? = runCatching {
        val o = JSONObject(json ?: return null)
        if (!o.has("requests")) return null
        val requests = o.getJSONArray("requests").let { a ->
            (0 until a.length()).map { i ->
                val r = a.getJSONObject(i)
                Request(r.getInt("id"), r.getString("url"), r.optString("post"), r.optString("type"))
            }
        }
        val events = o.optJSONArray("events")?.let { a ->
            (0 until a.length()).map { i ->
                val e = a.getJSONObject(i)
                Event(
                    e.getInt("kind"),
                    e.optLong("id"),
                    e.optString("title"),
                    e.optString("description"),
                    e.optInt("points"),
                    e.optString("badge"),
                    e.optString("extra"),
                )
            }
        }.orEmpty()
        Poll(o.optBoolean("active"), requests, events)
    }.getOrNull()

    /** A game achievement, for the menu. */
    data class Item(
        val id: Long,
        val title: String,
        val description: String,
        val points: Int,
        val unlocked: Boolean,
        val badge: String,
        val progress: String,
    )

    data class Achievements(val hardcore: Boolean, val items: List<Item>) {
        val unlocked get() = items.count { it.unlocked }
        val points get() = items.filter { it.unlocked }.sumOf { it.points }
        val total get() = items.sumOf { it.points }
    }

    /** Reads getCheevos; null with no identified game. */
    fun parseList(json: String?): Achievements? = runCatching {
        val o = JSONObject(json ?: return null)
        val a = o.optJSONArray("items") ?: return null
        val items = (0 until a.length()).map { i ->
            val e = a.getJSONObject(i)
            Item(
                e.optLong("id"),
                e.optString("title"),
                e.optString("description"),
                e.optInt("points"),
                e.optBoolean("unlocked"),
                e.optString("badge"),
                e.optString("progress"),
            )
        }
        // The missing ones first, as on the site.
        Achievements(o.optBoolean("hardcore"), items.sortedBy { it.unlocked })
    }.getOrNull()

    /** "unlocked/total points/total" from the game-identified event. */
    fun parseSummary(extra: String): IntArray? {
        val n = Regex("""(\d+)/(\d+) (\d+)/(\d+)""").matchEntire(extra.trim()) ?: return null
        return n.groupValues.drop(1).map { it.toInt() }.toIntArray()
    }

    /** Login result: the token, or the server's message. */
    sealed interface Login {
        data class Ok(val user: String, val token: String) : Login
        data class Failed(val message: String?) : Login
    }

    /** Reads the server's login2 response. */
    fun parseLogin(body: String?): Login {
        val o = runCatching { JSONObject(body ?: "") }.getOrNull() ?: return Login.Failed(null)
        val token = o.optString("Token")
        return if (o.optBoolean("Success") && token.isNotEmpty()) {
            Login.Ok(o.optString("User"), token)
        } else {
            Login.Failed(o.optString("Error").takeIf { it.isNotEmpty() })
        }
    }

    /**
     * Signs in with username and password (typed by the user) and returns the token,
     * which is what gets stored: the password doesn't. Blocks.
     */
    fun login(user: String, password: String): Login {
        val post = "r=login2&u=" + enc(user) + "&p=" + enc(password)
        val (status, body) = http(LOGIN_URL, post, "application/x-www-form-urlencoded")
        if (status <= 0) return Login.Failed(null)
        return parseLogin(body.toString(Charsets.UTF_8))
    }

    private fun enc(s: String) = URLEncoder.encode(s, "UTF-8")

    /**
     * Makes a request on the core's behalf. Returns the HTTP status (0 if there was no
     * response) and the body. Blocks.
     */
    fun http(url: String, post: String, type: String): Pair<Int, ByteArray> {
        return try {
            val u = URL(url)
            // Only the RetroAchievements server and its images.
            if (u.protocol != "https" || !(u.host == "retroachievements.org" || u.host.endsWith(".retroachievements.org"))) {
                return 0 to ByteArray(0)
            }
            val conn = u.openConnection() as HttpURLConnection
            try {
                conn.connectTimeout = TIMEOUT_MS
                conn.readTimeout = TIMEOUT_MS
                conn.setRequestProperty("User-Agent", USER_AGENT)
                if (post.isNotEmpty()) {
                    conn.requestMethod = "POST"
                    conn.doOutput = true
                    conn.setRequestProperty("Content-Type", type.ifEmpty { "application/x-www-form-urlencoded" })
                    conn.outputStream.use { it.write(post.toByteArray(Charsets.UTF_8)) }
                }
                val status = conn.responseCode
                val stream = if (status >= 400) conn.errorStream else conn.inputStream
                status to (stream?.use { it.readBytes() } ?: ByteArray(0))
            } finally {
                conn.disconnect()
            }
        } catch (e: IOException) {
            Log.w(TAG, "Sem resposta do servidor de conquistas", e)
            0 to ByteArray(0)
        }
    }

    /** The stored account (username and token; never the password). */
    class Account(context: Context) {
        private val prefs = context.getSharedPreferences("cheevos", Context.MODE_PRIVATE)

        val user: String? get() = prefs.getString("user", null)
        val token: String? get() = prefs.getString("token", null)
        val loggedIn: Boolean get() = !user.isNullOrEmpty() && !token.isNullOrEmpty()

        /** Hardcore mode: no state loading, cheats, rewind or slow motion; counts for the leaderboard. */
        var hardcore: Boolean
            get() = prefs.getBoolean("hardcore", false)
            set(v) = prefs.edit().putBoolean("hardcore", v).apply()

        fun save(user: String, token: String) = prefs.edit().putString("user", user).putString("token", token).apply()

        fun logout() = prefs.edit().remove("user").remove("token").apply()
    }
}
