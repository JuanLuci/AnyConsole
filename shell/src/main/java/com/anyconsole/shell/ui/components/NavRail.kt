package com.anyconsole.shell.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.ui.theme.AcTheme

data class RailItem(val label: String, val icon: ImageVector, val active: Boolean, val onClick: () -> Unit)

/** Trilho de 72 dp à esquerda: destinos em cima, ações ("Adicionar", "Pasta") embaixo. */
@Composable
fun NavRail(items: List<RailItem>, actions: List<RailItem>, modifier: Modifier = Modifier) {
    Column(
        modifier
            .fillMaxHeight()
            .width(72.dp)
            .padding(vertical = 20.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        items.forEach { RailButton(it) }
        Spacer(Modifier.weight(1f))
        actions.forEach { RailButton(it) }
    }
}

@Composable
private fun RailButton(item: RailItem) {
    val c = AcTheme.colors
    val tint by animateColorAsState(if (item.active) c.text else c.textMuted, label = "rail")
    FocusSurface(onClick = item.onClick, cornerRadius = 12.dp, growOnFocus = false) {
        Box(Modifier.width(60.dp).padding(vertical = 8.dp), contentAlignment = Alignment.Center) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Icon(item.icon, contentDescription = null, tint = tint, modifier = Modifier.size(22.dp))
                Spacer(Modifier.height(4.dp))
                Text(
                    item.label,
                    style = AcTheme.type.caption,
                    color = tint,
                    textAlign = TextAlign.Center,
                    maxLines = 1,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            if (item.active) {
                Box(
                    Modifier
                        .align(Alignment.CenterStart)
                        .padding(start = 0.dp)
                        .size(width = 3.dp, height = 22.dp)
                        .background(c.accent, RoundedCornerShape(2.dp)),
                )
            }
        }
    }
}
