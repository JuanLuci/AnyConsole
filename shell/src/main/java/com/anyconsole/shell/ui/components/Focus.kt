package com.anyconsole.shell.ui.components

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.ui.theme.AcMotion
import com.anyconsole.shell.ui.theme.AcTheme

/**
 * Clickable surface with AnyConsole's focus: an `accent` outline offset by
 * 3 dp, a slight scale-up and a press-down effect. Works the same for controller and touch.
 *
 * @param selected shows the fainter outline even without focus (the tile whose
 *   game is in the hero, for example).
 * @param onSecondary controller Y button (e.g. open details).
 */
@Composable
fun FocusSurface(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    cornerRadius: Dp = 12.dp,
    selected: Boolean = false,
    growOnFocus: Boolean = true,
    onFocused: (() -> Unit)? = null,
    onSecondary: (() -> Unit)? = null,
    content: @Composable () -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val pressed by interaction.collectIsPressedAsState()
    val accent = AcTheme.colors.accent

    LaunchedEffect(focused) { if (focused) onFocused?.invoke() }

    val ringAlpha by animateFloatAsState(
        targetValue = when {
            focused -> 1f
            selected -> 0.45f
            else -> 0f
        },
        animationSpec = AcMotion.focusRing,
        label = "ring",
    )
    val scale by animateFloatAsState(
        targetValue = when {
            pressed -> AcMotion.PRESS_SCALE
            growOnFocus && (focused || selected) -> AcMotion.FOCUS_SCALE
            else -> 1f
        },
        animationSpec = AcMotion.focusSpring,
        label = "scale",
    )

    Box(
        modifier
            .graphicsLayer { scaleX = scale; scaleY = scale }
            .drawWithContent {
                drawContent()
                if (ringAlpha > 0f) {
                    val gap = 3.dp.toPx()
                    val stroke = 2.dp.toPx()
                    val inset = gap + stroke / 2
                    drawRoundRect(
                        color = accent.copy(alpha = ringAlpha),
                        topLeft = Offset(-inset, -inset),
                        size = Size(size.width + inset * 2, size.height + inset * 2),
                        cornerRadius = CornerRadius(cornerRadius.toPx() + inset),
                        style = Stroke(stroke),
                    )
                }
            }
            .onKeyEvent { e ->
                if (onSecondary != null && e.type == KeyEventType.KeyUp && e.key == Key.ButtonY) {
                    onSecondary(); true
                } else {
                    false
                }
            }
            .clickable(interactionSource = interaction, indication = null, onClick = onClick),
    ) {
        content()
    }
}
