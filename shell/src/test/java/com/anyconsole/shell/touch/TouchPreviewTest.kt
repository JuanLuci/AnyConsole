package com.anyconsole.shell.touch

import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.File

/**
 * Draws each console's controller as SVG, on a single page (`index.html`),
 * to check the layout without the phone. Only runs with the
 * ANYCONSOLE_TOUCH_PREVIEW variable (the output folder):
 *
 *   $env:ANYCONSOLE_TOUCH_PREVIEW = "C:\tmp\touch"; .\gradlew.bat :shell:testPlayDebugUnitTest --tests "*TouchPreviewTest*"
 *
 * The blue circle around a stick is the area where the finger grabs it.
 */
class TouchPreviewTest {

    @Test
    fun renderLayouts() {
        val dir = System.getenv("ANYCONSOLE_TOUCH_PREVIEW")
        assumeTrue(!dir.isNullOrEmpty())
        val out = File(dir!!).apply { mkdirs() }
        val consoles = listOf("nes", "gba", "snes", "md", "ps1", "ps2", "psp", "n64", "gc", "wii", "saturn", "dc", "a2600")
        val html = StringBuilder("<!DOCTYPE html><meta charset=utf-8><body style='background:#111;color:#ccc;font:14px sans-serif'>")
        for (console in consoles) {
            html.append("<h3>$console</h3><div style='display:flex;gap:16px;align-items:flex-start'>")
            // 2400 x 1080 phone at 2.75 px per dp.
            for ((w, h) in listOf(2400f to 1080f, 1080f to 2400f)) {
                html.append(svg(console, w, h, if (w > h) 600 else 270))
            }
            html.append("</div>")
        }
        File(out, "index.html").writeText(html.toString())
    }

    private fun svg(console: String, w: Float, h: Float, width: Int): String {
        val s = StringBuilder("<svg xmlns='http://www.w3.org/2000/svg' width='$width' viewBox='0 0 $w $h' style='background:#283040'>")
        for (c in TouchLayout.layout(console, w, h, 2.75f)) {
            val style = "fill:rgba(255,255,255,${if (c.kind == TouchLayout.Kind.STICK) 0.12 else 0.25});stroke:rgba(255,255,255,.6);stroke-width:3"
            when (c.kind) {
                TouchLayout.Kind.PILL -> s.append(
                    "<rect x='${c.cx - c.r}' y='${c.cy - c.halfH}' width='${2 * c.r}' height='${2 * c.halfH}' rx='${c.halfH}' style='$style'/>",
                )
                else -> s.append("<circle cx='${c.cx}' cy='${c.cy}' r='${c.r}' style='$style'/>")
            }
            if (c.kind == TouchLayout.Kind.STICK) {
                s.append("<circle cx='${c.cx}' cy='${c.cy}' r='${1.5f * c.r}' style='fill:none;stroke:rgba(120,200,255,.6);stroke-width:3;stroke-dasharray:12 8'/>")
                s.append("<circle cx='${c.cx}' cy='${c.cy}' r='${0.45f * c.r}' style='$style'/>")
            }
            val label = when (c.kind) {
                TouchLayout.Kind.DPAD -> "✚"
                TouchLayout.Kind.STICK -> c.label
                else -> c.label
            }
            val size = if (c.kind == TouchLayout.Kind.PILL) c.halfH * 1.1f else c.r * (if (label.length > 1) 0.6f else 0.8f)
            s.append(
                "<text x='${c.cx}' y='${c.cy}' fill='white' font-family='sans-serif' font-weight='bold' font-size='$size' " +
                    "text-anchor='middle' dominant-baseline='central'>$label</text>",
            )
        }
        return s.append("</svg>").toString()
    }
}
