package com.anyconsole.shell.store

/** What the store warns about a core before it is downloaded. No value means nothing to say. */
enum class CoreWarning {
    /** Still early: it may not start, or may close mid-game, even on a strong phone. */
    EXPERIMENTAL,

    /** Works, but needs a strong phone. */
    HEAVY,
}

/**
 * Warnings keyed by the catalog's core id. Kept in the app so the catalog
 * format stays as it is. The list is kept by hand.
 */
object CoreWarnings {
    private val table = mapOf(
        "cemu" to CoreWarning.EXPERIMENTAL,
        "rpcs3" to CoreWarning.EXPERIMENTAL,
        "vita3k" to CoreWarning.EXPERIMENTAL,
        "xemu" to CoreWarning.EXPERIMENTAL,
        "xenia" to CoreWarning.EXPERIMENTAL,
        "dolphin" to CoreWarning.HEAVY,
        "armsx2" to CoreWarning.HEAVY,
        "lrps2" to CoreWarning.HEAVY,
        "play" to CoreWarning.HEAVY,
        "saturn" to CoreWarning.HEAVY,
        "yabasanshiro" to CoreWarning.HEAVY,
    )

    /** Null for an id the table doesn't know: no label. */
    fun of(id: String): CoreWarning? = table[id]
}
