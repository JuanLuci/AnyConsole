package com.anyconsole.shell.ui.theme

import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt

// Theme palettes. Pure Kotlin (colors as ARGB Int), so they can be tested on the JVM.
// The user picks only four colors; the other tokens come from them in derive(),
// which keeps any palette coherent (lines, secondary text, buttons).

/** The four colors the user picks. */
enum class PaletteSlot { Background, Surface, Accent, Text }

data class Palette(
    val id: String,
    /** Empty in built-in palettes: their name comes from the app's strings. */
    val name: String,
    val background: Int,
    val surface: Int,
    val accent: Int,
    val text: Int,
) {
    val isPreset: Boolean get() = id.startsWith(PRESET_PREFIX)

    operator fun get(slot: PaletteSlot): Int = when (slot) {
        PaletteSlot.Background -> background
        PaletteSlot.Surface -> surface
        PaletteSlot.Accent -> accent
        PaletteSlot.Text -> text
    }

    fun with(slot: PaletteSlot, color: Int): Palette {
        val c = color or OPAQUE
        return when (slot) {
            PaletteSlot.Background -> copy(background = c)
            PaletteSlot.Surface -> copy(surface = c)
            PaletteSlot.Accent -> copy(accent = c)
            PaletteSlot.Text -> copy(text = c)
        }
    }

    companion object {
        const val PRESET_PREFIX = "preset:"
        const val CUSTOM_PREFIX = "custom:"
    }
}

private const val OPAQUE = 0xFF000000.toInt()

/** Palettes that ship with the app. The first one is the default. */
object Presets {
    val Graphite = preset("graphite", 0xFF101216, 0xFF171A20, 0xFFEEF0F4, 0xFFEEF0F4)
    val Midnight = preset("midnight", 0xFF0D111C, 0xFF151B2A, 0xFF8EA6FF, 0xFFE9EDF7)
    val Ember = preset("ember", 0xFF15100E, 0xFF1F1815, 0xFFFF8F57, 0xFFF5EDE8)
    val Moss = preset("moss", 0xFF0E1411, 0xFF161E1A, 0xFF62D6A0, 0xFFE8F2EC)
    val Arcade = preset("arcade", 0xFF130F17, 0xFF1D1823, 0xFFFF6A93, 0xFFF3EDF5)
    val Paper = preset("paper", 0xFFF1EFEA, 0xFFFFFFFF, 0xFF2D57C8, 0xFF1A1C21)

    val all = listOf(Graphite, Midnight, Ember, Moss, Arcade, Paper)
    val default get() = Graphite

    fun byId(id: String): Palette? = all.firstOrNull { it.id == id }

    private fun preset(key: String, bg: Long, surface: Long, accent: Long, text: Long) =
        Palette(Palette.PRESET_PREFIX + key, "", bg.toInt(), surface.toInt(), accent.toInt(), text.toInt())
}

/** All color tokens, already derived from the palette. */
data class DerivedColors(
    val background: Int,
    val surface: Int,
    val surfaceRaised: Int,
    val line: Int,
    val text: Int,
    val textSecondary: Int,
    val textMuted: Int,
    val accent: Int,
    val onAccent: Int,
    val danger: Int,
    val success: Int,
    val ghost: Int,
    val ghostPressed: Int,
    val isDark: Boolean,
)

/** Readability problems. Those with [blocksSave] prevent saving: the UI would be unusable. */
enum class PaletteIssue(val blocksSave: Boolean) {
    /** Text almost invisible on the background or the cards (contrast < 3:1). */
    TextUnreadable(true),
    /** Readable text, but below 4.5:1. */
    TextLowContrast(false),
    /** Focus outline (accent) almost disappears on the background (< 2:1). */
    FocusHardToSee(false),
}

object PaletteMath {

    fun derive(p: Palette): DerivedColors {
        val dark = luminance(p.background) < 0.2
        return DerivedColors(
            background = p.background,
            surface = p.surface,
            // Ratios chosen so that Grafite yields the design's original values.
            surfaceRaised = lerp(p.surface, p.text, 0.035f),
            line = lerp(p.surface, p.text, 0.09f),
            text = p.text,
            textSecondary = lerp(p.text, p.background, 0.33f),
            textMuted = lerp(p.text, p.background, 0.58f),
            accent = p.accent,
            onAccent = onColor(p.accent, p.background, p.text),
            danger = if (dark) 0xFFFF6B6B.toInt() else 0xFFC93838.toInt(),
            success = if (dark) 0xFF4FD18B.toInt() else 0xFF1E8F55.toInt(),
            ghost = withAlpha(p.text, 0x1F),
            ghostPressed = withAlpha(p.text, 0x33),
            isDark = dark,
        )
    }

    fun issues(p: Palette): List<PaletteIssue> {
        val text = min(contrast(p.text, p.background), contrast(p.text, p.surface))
        return buildList {
            when {
                text < 3.0 -> add(PaletteIssue.TextUnreadable)
                text < 4.5 -> add(PaletteIssue.TextLowContrast)
            }
            if (contrast(p.accent, p.background) < 2.0) add(PaletteIssue.FocusHardToSee)
        }
    }

    /**
     * Text color on [accent]: the palette's background or text, whichever has
     * more contrast; black or white if neither reaches 4.5:1.
     */
    fun onColor(accent: Int, background: Int, text: Int): Int {
        val own = listOf(background, text).maxBy { contrast(it, accent) }
        if (contrast(own, accent) >= 4.5) return own
        return listOf(OPAQUE, -1).maxBy { contrast(it, accent) }
    }

    /** Relative luminance (WCAG 2), from 0 to 1. */
    fun luminance(color: Int): Double {
        fun channel(v: Int): Double {
            val s = v / 255.0
            return if (s <= 0.03928) s / 12.92 else ((s + 0.055) / 1.055).pow(2.4)
        }
        return 0.2126 * channel(red(color)) + 0.7152 * channel(green(color)) + 0.0722 * channel(blue(color))
    }

    /** WCAG contrast ratio, from 1 to 21. */
    fun contrast(a: Int, b: Int): Double {
        val la = luminance(a)
        val lb = luminance(b)
        return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)
    }

    fun lerp(a: Int, b: Int, t: Float): Int = rgb(
        (red(a) + (red(b) - red(a)) * t).roundToInt(),
        (green(a) + (green(b) - green(a)) * t).roundToInt(),
        (blue(a) + (blue(b) - blue(a)) * t).roundToInt(),
    )

    fun withAlpha(color: Int, alpha: Int): Int = (color and 0x00FFFFFF) or (alpha.coerceIn(0, 255) shl 24)

    /** "#RRGGBB", uppercase. */
    fun toHex(color: Int): String = "#%06X".format(color and 0x00FFFFFF)

    /** Accepts "RGB", "RRGGBB", with or without "#". Returns null if it isn't a color. */
    fun parseHex(input: String): Int? {
        val s = input.trim().removePrefix("#")
        if (s.isEmpty() || s.any { it.digitToIntOrNull(16) == null }) return null
        val six = when (s.length) {
            3 -> s.map { "$it$it" }.joinToString("")
            6 -> s
            else -> return null
        }
        return six.toInt(16) or OPAQUE
    }

    /** Hue 0..360, saturation and brightness 0..1. */
    fun toHsv(color: Int): FloatArray {
        val r = red(color) / 255f
        val g = green(color) / 255f
        val b = blue(color) / 255f
        val mx = max(r, max(g, b))
        val mn = min(r, min(g, b))
        val d = mx - mn
        val h = when {
            d == 0f -> 0f
            mx == r -> 60f * (((g - b) / d) % 6f)
            mx == g -> 60f * ((b - r) / d + 2f)
            else -> 60f * ((r - g) / d + 4f)
        }.let { if (it < 0f) it + 360f else it }
        return floatArrayOf(h, if (mx == 0f) 0f else d / mx, mx)
    }

    fun fromHsv(h: Float, s: Float, v: Float): Int {
        val hh = ((h % 360f) + 360f) % 360f
        val c = v * s
        val x = c * (1 - abs((hh / 60f) % 2f - 1))
        val m = v - c
        val (r, g, b) = when {
            hh < 60f -> Triple(c, x, 0f)
            hh < 120f -> Triple(x, c, 0f)
            hh < 180f -> Triple(0f, c, x)
            hh < 240f -> Triple(0f, x, c)
            hh < 300f -> Triple(x, 0f, c)
            else -> Triple(c, 0f, x)
        }
        return rgb(((r + m) * 255).roundToInt(), ((g + m) * 255).roundToInt(), ((b + m) * 255).roundToInt())
    }

    private fun rgb(r: Int, g: Int, b: Int): Int =
        OPAQUE or (r.coerceIn(0, 255) shl 16) or (g.coerceIn(0, 255) shl 8) or b.coerceIn(0, 255)

    private fun red(c: Int) = (c shr 16) and 0xFF
    private fun green(c: Int) = (c shr 8) and 0xFF
    private fun blue(c: Int) = c and 0xFF
}
