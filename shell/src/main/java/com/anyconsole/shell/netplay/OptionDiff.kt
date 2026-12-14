package com.anyconsole.shell.netplay

/**
 * An option of the core with a different value on each side ([here] on this device, [there]
 * on the other). Some change the emulation and the games then drift apart (a desync), so the
 * players are warned; nothing is refused, since a phone and a PC differ in some options by nature.
 */
data class OptionDiff(val key: String, val here: String, val there: String) {
    companion object {
        /**
         * Option keys that never change the emulation (a renderer, say), so a difference in them
         * is no warning. Each entry needs a link, in a comment, to the core's code that shows it;
         * none has been read yet, so the list starts empty. Keep it the same as
         * `IGNORED_OPTIONS` in runtime/winhost/src/online.rs.
         */
        val IGNORED: Set<String> = emptySet()

        /**
         * The options set on both sides with different values, in this side's order. A key only
         * one side has is left out (another build of the core, or no options at all), and so
         * are the [ignored] ones. If the other side repeats a key, its last value counts.
         */
        fun between(
            here: List<Pair<String, String>>,
            there: List<Pair<String, String>>,
            ignored: Set<String> = IGNORED,
        ): List<OptionDiff> {
            val theirs = there.toMap()
            return here.mapNotNull { (key, value) ->
                val other = theirs[key] ?: return@mapNotNull null
                if (key in ignored || other == value) null else OptionDiff(key, value, other)
            }
        }
    }
}
