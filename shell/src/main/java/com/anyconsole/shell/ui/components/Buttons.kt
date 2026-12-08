package com.anyconsole.shell.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.ui.theme.AcTheme

enum class AcButtonStyle { Primary, Secondary, Danger }

@Composable
fun AcButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    style: AcButtonStyle = AcButtonStyle.Secondary,
    focusRequester: FocusRequester? = null,
    enabled: Boolean = true,
) {
    val c = AcTheme.colors
    val (bg, fg) = when (style) {
        AcButtonStyle.Primary -> c.accent to c.onAccent
        AcButtonStyle.Secondary -> c.ghost to c.text
        AcButtonStyle.Danger -> Color.Transparent to c.danger
    }
    FocusSurface(
        // Disabled stays focusable, so controller users can read the reason next to it.
        onClick = { if (enabled) onClick() },
        cornerRadius = 8.dp,
        growOnFocus = false,
        modifier = modifier
            .then(if (focusRequester != null) Modifier.focusRequester(focusRequester) else Modifier),
    ) {
        Row(
            Modifier
                .alpha(if (enabled) 1f else 0.4f)
                .background(bg, AcTheme.shapes.small)
                .height(40.dp)
                .padding(horizontal = 18.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (icon != null) Icon(icon, contentDescription = null, tint = fg, modifier = Modifier.size(18.dp))
            Text(text, style = AcTheme.type.label, color = fg)
        }
    }
}
