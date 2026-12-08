package com.anyconsole.shell.ui.appearance

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.ui.components.FocusSurface
import com.anyconsole.shell.ui.theme.AcTheme
import kotlin.math.roundToInt

/** Focus outline matching [FocusSurface]'s, for controls that aren't clickable. */
private fun Modifier.focusRing(focused: Boolean, color: Color, corner: Dp): Modifier = drawWithContent {
    drawContent()
    if (focused) {
        val gap = 3.dp.toPx()
        val stroke = 2.dp.toPx()
        val inset = gap + stroke / 2
        drawRoundRect(
            color,
            Offset(-inset, -inset),
            Size(size.width + inset * 2, size.height + inset * 2),
            CornerRadius(corner.toPx() + inset),
            style = Stroke(stroke),
        )
    }
}

/**
 * 0-to-1 bar showing the gradient of its own scale (hue, saturation, brightness).
 * Tap or drag on touch; left/right on a controller (holding repeats).
 */
@Composable
fun ColorSlider(
    label: String,
    value: Float,
    onValueChange: (Float) -> Unit,
    track: Brush,
    thumb: Color,
    valueText: String,
    modifier: Modifier = Modifier,
    step: Float = 1f / 50f,
) {
    val c = AcTheme.colors
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val latest by rememberUpdatedState(onValueChange)
    val current by rememberUpdatedState(value)
    val thumbRadius = 9.dp

    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text(label, style = AcTheme.type.caption, color = c.textSecondary, modifier = Modifier.width(78.dp), maxLines = 1)
        Box(
            Modifier
                .weight(1f)
                .height(26.dp)
                .semantics {
                    contentDescription = label
                    stateDescription = valueText
                }
                .focusRing(focused, c.accent, 13.dp)
                .onKeyEvent { e ->
                    if (e.type != KeyEventType.KeyDown) return@onKeyEvent false
                    when (e.key) {
                        Key.DirectionLeft -> { latest((current - step).coerceIn(0f, 1f)); true }
                        Key.DirectionRight -> { latest((current + step).coerceIn(0f, 1f)); true }
                        else -> false
                    }
                }
                .focusable(interactionSource = interaction)
                .pointerInput(Unit) {
                    val inset = thumbRadius.toPx()
                    detectTapGestures { latest(((it.x - inset) / (size.width - inset * 2)).coerceIn(0f, 1f)) }
                }
                .pointerInput(Unit) {
                    val inset = thumbRadius.toPx()
                    detectHorizontalDragGestures { change, _ ->
                        change.consume()
                        latest(((change.position.x - inset) / (size.width - inset * 2)).coerceIn(0f, 1f))
                    }
                }
                .drawBehind {
                    val inset = thumbRadius.toPx()
                    val trackH = 10.dp.toPx()
                    drawRoundRect(
                        track,
                        Offset(inset, (size.height - trackH) / 2),
                        Size(size.width - inset * 2, trackH),
                        CornerRadius(trackH / 2),
                    )
                    val center = Offset(inset + value * (size.width - inset * 2), size.height / 2)
                    drawCircle(Color.Black.copy(alpha = 0.45f), radius = inset + 1.dp.toPx(), center = center)
                    drawCircle(Color.White, radius = inset, center = center)
                    drawCircle(thumb, radius = inset - 2.5.dp.toPx(), center = center)
                },
        )
        Text(
            valueText,
            style = AcTheme.type.caption,
            color = c.textMuted,
            modifier = Modifier.width(44.dp).padding(start = 10.dp),
            maxLines = 1,
        )
    }
}

/** Single-line text field with the app's look. */
@Composable
fun AcTextField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    prefix: String? = null,
    capitalization: KeyboardCapitalization = KeyboardCapitalization.Sentences,
    /** Password: hidden on screen, and the keyboard neither stores nor corrects it. */
    password: Boolean = false,
) {
    val c = AcTheme.colors
    var focused by remember { mutableStateOf(false) }
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        singleLine = true,
        textStyle = AcTheme.type.label.copy(color = c.text),
        cursorBrush = SolidColor(c.accent),
        keyboardOptions = if (password) {
            KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.Password, autoCorrectEnabled = false)
        } else {
            KeyboardOptions(capitalization = capitalization)
        },
        visualTransformation = if (password) {
            androidx.compose.ui.text.input.PasswordVisualTransformation()
        } else {
            androidx.compose.ui.text.input.VisualTransformation.None
        },
        modifier = modifier
            .onFocusChanged { focused = it.isFocused }
            .focusRing(focused, c.accent, 8.dp),
        decorationBox = { inner ->
            Row(
                Modifier
                    .background(c.surfaceRaised, AcTheme.shapes.small)
                    .border(1.dp, c.line, AcTheme.shapes.small)
                    .height(40.dp)
                    .padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (prefix != null) Text(prefix, style = AcTheme.type.label, color = c.textMuted)
                Box(Modifier.weight(1f)) {
                    if (value.isEmpty()) Text(placeholder, style = AcTheme.type.label, color = c.textMuted, maxLines = 1)
                    inner()
                }
            }
        },
    )
}

/** One of the palette's four colors: a color dot and the name. */
@Composable
fun SlotChip(
    label: String,
    color: Color,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = AcTheme.colors
    FocusSurface(onClick = onClick, selected = selected, growOnFocus = false, cornerRadius = 10.dp, modifier = modifier) {
        Column(
            Modifier
                .width(72.dp)
                .background(if (selected) c.surfaceRaised else Color.Transparent, AcTheme.shapes.small)
                .padding(vertical = 8.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            Box(
                Modifier
                    .size(26.dp)
                    .background(color, CircleShape)
                    .border(1.dp, c.line, CircleShape),
            )
            Text(label, style = AcTheme.type.caption, color = if (selected) c.text else c.textSecondary, maxLines = 1)
        }
    }
}

/** A 0..1 value as a percentage, for the labels next to the bars. */
fun percent(v: Float): String = "${(v * 100).roundToInt()}%"

/** Default vertical spacing between the editor's rows. */
@Composable
fun EditorGap(height: Dp = 12.dp) = Spacer(Modifier.height(height))
