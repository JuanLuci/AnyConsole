package com.anyconsole.shell.ui.components

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathBuilder
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

/**
 * Ícones próprios, em traço de 1.8 numa grade de 24. Desenhados aqui pra não
 * puxar a biblioteca inteira de ícones do Material e pra manter um traço só.
 */
object AcIcons {

    val Library: ImageVector by lazy {
        icon("library") {
            roundRect(3.5f, 3.5f, 7f, 7f)
            roundRect(13.5f, 3.5f, 7f, 7f)
            roundRect(3.5f, 13.5f, 7f, 7f)
            roundRect(13.5f, 13.5f, 7f, 7f)
        }
    }

    val Cores: ImageVector by lazy {
        icon("cores") {
            roundRect(6f, 6f, 12f, 12f)
            roundRect(9.5f, 9.5f, 5f, 5f)
            for (p in listOf(9f, 12f, 15f)) {
                line(p, 2.5f, p, 6f); line(p, 18f, p, 21.5f)
                line(2.5f, p, 6f, p); line(18f, p, 21.5f, p)
            }
        }
    }

    val Add: ImageVector by lazy {
        icon("add") { line(12f, 5f, 12f, 19f); line(5f, 12f, 19f, 12f) }
    }

    val Play: ImageVector by lazy {
        ImageVector.Builder("play", 24.dp, 24.dp, 24f, 24f).apply {
            path(fill = SolidColor(Color.Black), strokeLineJoin = StrokeJoin.Round) {
                moveTo(8f, 5.2f); lineTo(19f, 12f); lineTo(8f, 18.8f); close()
            }
        }.build()
    }

    val Info: ImageVector by lazy {
        icon("info") {
            circle(12f, 12f, 9f)
            line(12f, 11f, 12f, 16.5f)
            line(12f, 7.6f, 12f, 7.7f)
        }
    }

    val Refresh: ImageVector by lazy {
        icon("refresh") {
            // Volta quase inteira no sentido anti-horário, com a seta no alto à esquerda.
            moveTo(4.5f, 12f)
            arcTo(7.5f, 7.5f, 0f, isMoreThanHalf = true, isPositiveArc = false, 12f, 4.5f)
            arcTo(8.1f, 8.1f, 0f, isMoreThanHalf = false, isPositiveArc = false, 6.4f, 6.8f)
            lineTo(4.5f, 8.7f)
            moveTo(4.5f, 4.5f); lineTo(4.5f, 8.7f); lineTo(8.7f, 8.7f)
        }
    }

    val Trash: ImageVector by lazy {
        icon("trash") {
            line(4.5f, 7f, 19.5f, 7f)
            moveTo(9.5f, 7f); lineTo(9.5f, 4.5f); lineTo(14.5f, 4.5f); lineTo(14.5f, 7f)
            moveTo(6.5f, 7f); lineTo(7.5f, 19.5f); lineTo(16.5f, 19.5f); lineTo(17.5f, 7f)
        }
    }

    val OpenExternal: ImageVector by lazy {
        icon("open") {
            moveTo(18.5f, 13.5f); lineTo(18.5f, 19.5f); lineTo(4.5f, 19.5f); lineTo(4.5f, 5.5f); lineTo(10.5f, 5.5f)
            line(13.5f, 4.5f, 19.5f, 4.5f); line(19.5f, 4.5f, 19.5f, 10.5f); line(19.5f, 4.5f, 11f, 13f)
        }
    }

    val Gamepad: ImageVector by lazy {
        icon("gamepad") {
            moveTo(7f, 6.5f); lineTo(17f, 6.5f)
            arcTo(4.5f, 4.5f, 0f, isMoreThanHalf = false, isPositiveArc = true, 21.4f, 11f)
            lineTo(21.9f, 15.5f)
            arcTo(2.6f, 2.6f, 0f, isMoreThanHalf = false, isPositiveArc = true, 17.5f, 17.4f)
            lineTo(15.5f, 15.5f); lineTo(8.5f, 15.5f); lineTo(6.5f, 17.4f)
            arcTo(2.6f, 2.6f, 0f, isMoreThanHalf = false, isPositiveArc = true, 2.1f, 15.5f)
            lineTo(2.6f, 11f)
            arcTo(4.5f, 4.5f, 0f, isMoreThanHalf = false, isPositiveArc = true, 7f, 6.5f)
            close()
            line(8f, 9.5f, 8f, 12.5f); line(6.5f, 11f, 9.5f, 11f)
            line(15.5f, 10f, 15.5f, 10.1f); line(17.5f, 12f, 17.5f, 12.1f)
        }
    }

    /** Paleta de pintor: o destino "Tema". */
    val Palette: ImageVector by lazy {
        icon("palette") {
            moveTo(12f, 3.5f)
            arcTo(8.5f, 8.5f, 0f, isMoreThanHalf = false, isPositiveArc = false, 12f, 20.5f)
            arcTo(1.8f, 1.8f, 0f, isMoreThanHalf = false, isPositiveArc = false, 13.4f, 17.6f)
            arcTo(2.2f, 2.2f, 0f, isMoreThanHalf = false, isPositiveArc = true, 15.6f, 14.5f)
            lineTo(17.5f, 14.5f)
            arcTo(3f, 3f, 0f, isMoreThanHalf = false, isPositiveArc = false, 20.5f, 11.5f)
            arcTo(8.5f, 8f, 0f, isMoreThanHalf = false, isPositiveArc = false, 12f, 3.5f)
            close()
            circle(7.8f, 11f, 1.1f)
            circle(10.2f, 7.4f, 1.1f)
            circle(14.6f, 7.6f, 1.1f)
        }
    }

    /** Três controles deslizantes: o destino "Opções". */
    val Sliders: ImageVector by lazy {
        icon("sliders") {
            line(4f, 7f, 7f, 7f); circle(9f, 7f, 2f); line(11f, 7f, 20f, 7f)
            line(4f, 12f, 13f, 12f); circle(15f, 12f, 2f); line(17f, 12f, 20f, 12f)
            line(4f, 17f, 5f, 17f); circle(7f, 17f, 2f); line(9f, 17f, 20f, 17f)
        }
    }

    val Folder: ImageVector by lazy {
        icon("folder") {
            moveTo(3.5f, 7f); lineTo(3.5f, 17.5f)
            arcTo(1.5f, 1.5f, 0f, false, false, 5f, 19f)
            lineTo(19f, 19f); arcTo(1.5f, 1.5f, 0f, false, false, 20.5f, 17.5f)
            lineTo(20.5f, 9.5f); arcTo(1.5f, 1.5f, 0f, false, false, 19f, 8f)
            lineTo(12f, 8f); lineTo(10f, 5f); lineTo(5f, 5f)
            arcTo(1.5f, 1.5f, 0f, false, false, 3.5f, 6.5f)
            close()
        }
    }

    val Check: ImageVector by lazy {
        icon("check") { moveTo(5f, 12.5f); lineTo(9.8f, 17f); lineTo(19f, 7.5f) }
    }

    private fun icon(name: String, block: PathBuilder.() -> Unit): ImageVector =
        ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f).apply {
            path(
                stroke = SolidColor(Color.Black),
                strokeLineWidth = 1.8f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
                pathBuilder = block,
            )
        }.build()

    private fun PathBuilder.line(x1: Float, y1: Float, x2: Float, y2: Float) {
        moveTo(x1, y1); lineTo(x2, y2)
    }

    private fun PathBuilder.roundRect(x: Float, y: Float, w: Float, h: Float, r: Float = 1.8f) {
        moveTo(x + r, y)
        lineTo(x + w - r, y); arcTo(r, r, 0f, false, true, x + w, y + r)
        lineTo(x + w, y + h - r); arcTo(r, r, 0f, false, true, x + w - r, y + h)
        lineTo(x + r, y + h); arcTo(r, r, 0f, false, true, x, y + h - r)
        lineTo(x, y + r); arcTo(r, r, 0f, false, true, x + r, y)
        close()
    }

    private fun PathBuilder.circle(cx: Float, cy: Float, r: Float) {
        moveTo(cx, cy - r)
        arcTo(r, r, 0f, true, true, cx, cy + r)
        arcTo(r, r, 0f, true, true, cx, cy - r)
        close()
    }
}
