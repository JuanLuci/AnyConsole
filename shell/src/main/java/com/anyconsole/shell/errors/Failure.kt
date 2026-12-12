package com.anyconsole.shell.errors

import android.content.Context
import com.anyconsole.core.pkg.PackageRejected
import com.anyconsole.shell.R
import com.anyconsole.shell.library.Archives
import com.anyconsole.shell.store.CoreStore
import java.net.ConnectException
import java.net.NoRouteToHostException
import java.net.PortUnreachableException
import java.net.SocketTimeoutException
import java.net.UnknownHostException
import java.util.zip.ZipException

/**
 * What went wrong, in terms the user can act on. The app says it in the user's
 * language; exception messages are only details, and not always in that language.
 */
enum class FailureKind {
    NO_CONNECTION,
    CHECKSUM,
    NO_SPACE,
    DAMAGED,
    NEWER_APP,

    /** A core refused the game; its own words are the detail. */
    CORE_REFUSED,

    /** Anything else: a general sentence, with the detail below it. */
    OTHER,
}

/**
 * A failure to show: [kind] picks the translated sentence, [detail] is the technical
 * text shown below it as it came, or null when the sentence says it all.
 */
data class Failure(val kind: FailureKind, val detail: String? = null) {

    companion object {

        /** The failure an exception stands for; its message is kept only when nothing better is known. */
        fun of(e: Throwable): Failure {
            val chain = generateSequence(e) { it.cause }.take(MAX_CAUSES).toList()
            for (t in chain) {
                when (t) {
                    is PackageRejected -> return Failure(
                        when (t.reason) {
                            PackageRejected.Reason.DAMAGED -> FailureKind.DAMAGED
                            PackageRejected.Reason.NEWER_APP -> FailureKind.NEWER_APP
                        },
                    )
                    is CoreStore.ChecksumMismatch -> return Failure(FailureKind.CHECKSUM)
                    is Archives.Unreadable -> if (t.reason == Archives.Reason.DAMAGED) return Failure(FailureKind.DAMAGED)
                }
            }
            // The disk being full shows up as an errno in the message, whatever was writing.
            if (chain.any { t -> t.message?.let { "ENOSPC" in it || "No space left on device" in it } == true }) {
                return Failure(FailureKind.NO_SPACE)
            }
            for (t in chain) {
                when (t) {
                    is UnknownHostException, is ConnectException, is NoRouteToHostException,
                    is PortUnreachableException, is SocketTimeoutException,
                    -> return Failure(FailureKind.NO_CONNECTION)
                    is ZipException, is org.json.JSONException -> return Failure(FailureKind.DAMAGED)
                }
            }
            return Failure(FailureKind.OTHER, e.message?.takeIf { it.isNotBlank() } ?: e.javaClass.simpleName)
        }

        /**
         * A core that refused a game. Its reason crosses the process boundary as text,
         * in the core's language (old cores send Portuguese), and often names the
         * missing BIOS, so it stays visible as the detail.
         */
        fun fromCore(message: String?): Failure = Failure(FailureKind.CORE_REFUSED, message?.trim()?.takeIf { it.isNotEmpty() })

        private const val MAX_CAUSES = 8
    }
}

/** The translated sentence for each kind. */
fun FailureKind.reason(): Int = when (this) {
    FailureKind.NO_CONNECTION -> R.string.error_no_connection
    FailureKind.CHECKSUM -> R.string.error_checksum
    FailureKind.NO_SPACE -> R.string.error_no_space
    FailureKind.DAMAGED -> R.string.error_damaged
    FailureKind.NEWER_APP -> R.string.error_newer_app
    FailureKind.CORE_REFUSED -> R.string.error_core_refused
    FailureKind.OTHER -> R.string.error_other
}

/**
 * The text to show: the kind's sentence, inside [frame] ("Could not add: %1$s") when
 * there is one, with the detail on the lines below it.
 */
fun Failure.text(context: Context, frame: Int? = null): String {
    val sentence = context.getString(kind.reason())
    val line = if (frame != null) context.getString(frame, sentence) else sentence
    return if (detail == null) line else "$line\n$detail"
}
