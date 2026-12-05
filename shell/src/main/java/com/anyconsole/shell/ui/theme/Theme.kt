package com.anyconsole.shell.ui.theme

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.anyconsole.shell.R

// Tokens do design "Destaque". Ver docs/design.md.
// Nenhuma tela usa cor, fonte ou raio fora daqui. As cores vêm da paleta em
// uso (Palette.kt); os valores padrão abaixo são os da Grafite.

@Immutable
data class AcColors(
    val background: Color = Color(0xFF101216),
    val surface: Color = Color(0xFF171A20),
    val surfaceRaised: Color = Color(0xFF1E222A),
    val line: Color = Color(0xFF2A2F39),
    val text: Color = Color(0xFFEEF0F4),
    val textSecondary: Color = Color(0xFFA4AAB7),
    val textMuted: Color = Color(0xFF6E7483),
    val accent: Color = Color(0xFFEEF0F4),
    val onAccent: Color = Color(0xFF101216),
    val danger: Color = Color(0xFFFF6B6B),
    val success: Color = Color(0xFF4FD18B),
    /** Botão secundário e fundo de pílula sobre a arte. */
    val ghost: Color = Color(0x1FFFFFFF),
    val ghostPressed: Color = Color(0x33FFFFFF),
    /** Fundos das capas geradas: escuros e dessaturados, pra não brigar com o texto. */
    val covers: List<Color> = listOf(
        Color(0xFF33466B), Color(0xFF3A2C22), Color(0xFF21392F), Color(0xFF3B2338),
        Color(0xFF2E3B44), Color(0xFF443A1E), Color(0xFF2B2A45), Color(0xFF402626),
    ),
    val isDark: Boolean = true,
) {
    companion object {
        /** Tokens da [palette]. As capas geradas não mudam com o tema. */
        fun of(palette: Palette): AcColors {
            val d = PaletteMath.derive(palette)
            return AcColors(
                background = Color(d.background),
                surface = Color(d.surface),
                surfaceRaised = Color(d.surfaceRaised),
                line = Color(d.line),
                text = Color(d.text),
                textSecondary = Color(d.textSecondary),
                textMuted = Color(d.textMuted),
                accent = Color(d.accent),
                onAccent = Color(d.onAccent),
                danger = Color(d.danger),
                success = Color(d.success),
                ghost = Color(d.ghost),
                ghostPressed = Color(d.ghostPressed),
                isDark = d.isDark,
            )
        }
    }
}

// Instâncias estáticas da Manrope variável (500, 700, 800), geradas com
// fontTools: a variação de peso em fonte de recurso não era aplicada.
val Manrope = FontFamily(
    Font(R.font.manrope_medium, FontWeight(500)),
    Font(R.font.manrope_bold, FontWeight(700)),
    Font(R.font.manrope_extrabold, FontWeight(800)),
)

@Immutable
data class AcType(
    val display: TextStyle = TextStyle(fontFamily = Manrope, fontWeight = FontWeight(800), fontSize = 34.sp, lineHeight = 38.sp, letterSpacing = (-0.5).sp),
    val title: TextStyle = TextStyle(fontFamily = Manrope, fontWeight = FontWeight(800), fontSize = 22.sp, lineHeight = 28.sp),
    val heading: TextStyle = TextStyle(fontFamily = Manrope, fontWeight = FontWeight(700), fontSize = 15.sp, lineHeight = 20.sp),
    val body: TextStyle = TextStyle(fontFamily = Manrope, fontWeight = FontWeight(500), fontSize = 14.sp, lineHeight = 21.sp),
    val label: TextStyle = TextStyle(fontFamily = Manrope, fontWeight = FontWeight(700), fontSize = 13.sp, lineHeight = 18.sp),
    val overline: TextStyle = TextStyle(fontFamily = Manrope, fontWeight = FontWeight(700), fontSize = 11.sp, lineHeight = 14.sp, letterSpacing = 1.2.sp),
    val caption: TextStyle = TextStyle(fontFamily = Manrope, fontWeight = FontWeight(500), fontSize = 12.sp, lineHeight = 16.sp),
)

@Immutable
data class AcShapes(
    val small: RoundedCornerShape = RoundedCornerShape(8.dp),
    val medium: RoundedCornerShape = RoundedCornerShape(12.dp),
    val large: RoundedCornerShape = RoundedCornerShape(16.dp),
)

object AcMotion {
    /** Escala do tile em foco: mola sem quique. */
    val focusSpring = spring<Float>(dampingRatio = Spring.DampingRatioNoBouncy, stiffness = Spring.StiffnessMediumLow)
    val focusRing = tween<Float>(durationMillis = 120)
    const val HERO_FADE_MS = 220
    const val SCREEN_FADE_MS = 180
    val standard = FastOutSlowInEasing
    const val FOCUS_SCALE = 1.06f
    const val PRESS_SCALE = 0.96f
}

private val LocalAcColors = staticCompositionLocalOf { AcColors() }
private val LocalAcType = staticCompositionLocalOf { AcType() }
private val LocalAcShapes = staticCompositionLocalOf { AcShapes() }

object AcTheme {
    val colors: AcColors @Composable get() = LocalAcColors.current
    val type: AcType @Composable get() = LocalAcType.current
    val shapes: AcShapes @Composable get() = LocalAcShapes.current
}

@Composable
fun AnyConsoleTheme(palette: Palette = Presets.default, content: @Composable () -> Unit) {
    val colors = remember(palette) { AcColors.of(palette) }
    // O Material3 só é usado por baixo (diálogos, seleção de texto); as cores
    // dele apontam pros nossos tokens pra nada vazar com o roxo padrão.
    val material = if (colors.isDark) {
        darkColorScheme(
            primary = colors.accent, onPrimary = colors.onAccent,
            background = colors.background, onBackground = colors.text,
            surface = colors.surface, onSurface = colors.text,
            surfaceVariant = colors.surfaceRaised, onSurfaceVariant = colors.textSecondary,
            outline = colors.line, error = colors.danger,
        )
    } else {
        lightColorScheme(
            primary = colors.accent, onPrimary = colors.onAccent,
            background = colors.background, onBackground = colors.text,
            surface = colors.surface, onSurface = colors.text,
            surfaceVariant = colors.surfaceRaised, onSurfaceVariant = colors.textSecondary,
            outline = colors.line, error = colors.danger,
        )
    }
    CompositionLocalProvider(
        LocalAcColors provides colors,
        LocalAcType provides AcType(),
        LocalAcShapes provides AcShapes(),
    ) {
        MaterialTheme(colorScheme = material, content = content)
    }
}

/** Só as cores de outra paleta, pra prévias (miniaturas e editor). */
@Composable
fun WithPalette(palette: Palette, content: @Composable () -> Unit) {
    val colors = remember(palette) { AcColors.of(palette) }
    CompositionLocalProvider(LocalAcColors provides colors, content = content)
}
