package com.anyconsole.shell.ui.appearance

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.anyconsole.shell.R
import com.anyconsole.shell.ui.components.AcIcons
import com.anyconsole.shell.ui.theme.AcTheme
import com.anyconsole.shell.ui.theme.Palette
import com.anyconsole.shell.ui.theme.Presets
import com.anyconsole.shell.ui.theme.WithPalette

/** Nome pra mostrar: as prontas vêm traduzidas, as do usuário têm o nome que ele deu. */
@Composable
fun paletteName(p: Palette): String = when (p.id) {
    Presets.Graphite.id -> stringResource(R.string.preset_graphite)
    Presets.Midnight.id -> stringResource(R.string.preset_midnight)
    Presets.Ember.id -> stringResource(R.string.preset_ember)
    Presets.Moss.id -> stringResource(R.string.preset_moss)
    Presets.Arcade.id -> stringResource(R.string.preset_arcade)
    Presets.Paper.id -> stringResource(R.string.preset_paper)
    else -> p.name
}

/**
 * Miniatura da biblioteca pintada com a [palette]: trilho, destaque com botões,
 * fileira de tiles (o primeiro em foco) e um cartão em `surface` à direita.
 */
@Composable
fun PaletteThumb(palette: Palette, modifier: Modifier = Modifier) {
    WithPalette(palette) {
        val c = AcTheme.colors
        Canvas(modifier) {
            val w = size.width
            val h = size.height
            val r = CornerRadius(2.dp.toPx())
            drawRect(c.background)

            // Trilho: dois ícones e a barra do item ativo.
            drawRoundRect(c.accent, Offset(w * 0.02f, h * 0.17f), Size(2.dp.toPx(), h * 0.12f), r)
            drawCircle(c.text, radius = h * 0.035f, center = Offset(w * 0.07f, h * 0.23f))
            drawCircle(c.textMuted, radius = h * 0.035f, center = Offset(w * 0.07f, h * 0.38f))

            val x0 = w * 0.15f
            drawRoundRect(c.textSecondary, Offset(x0, h * 0.15f), Size(w * 0.2f, h * 0.045f), r)
            drawRoundRect(c.text, Offset(x0, h * 0.24f), Size(w * 0.36f, h * 0.085f), r)
            // Botão principal e secundário.
            val pill = CornerRadius(3.dp.toPx())
            drawRoundRect(c.accent, Offset(x0, h * 0.40f), Size(w * 0.17f, h * 0.13f), pill)
            drawRoundRect(c.onAccent, Offset(x0 + w * 0.045f, h * 0.45f), Size(w * 0.08f, h * 0.035f), r)
            drawRoundRect(c.ghost, Offset(x0 + w * 0.2f, h * 0.40f), Size(w * 0.14f, h * 0.13f), pill)

            // Cartão (diálogo/cores) em surface, com a linha de 1 dp.
            val card = Offset(w * 0.64f, h * 0.13f)
            val cardSize = Size(w * 0.3f, h * 0.42f)
            drawRoundRect(c.surface, card, cardSize, CornerRadius(4.dp.toPx()))
            drawRoundRect(c.line, card, cardSize, CornerRadius(4.dp.toPx()), style = Stroke(1.dp.toPx()))
            drawRoundRect(c.text, card + Offset(w * 0.03f, h * 0.08f), Size(w * 0.16f, h * 0.05f), r)
            drawRoundRect(c.textSecondary, card + Offset(w * 0.03f, h * 0.17f), Size(w * 0.22f, h * 0.035f), r)
            drawRoundRect(c.textMuted, card + Offset(w * 0.03f, h * 0.24f), Size(w * 0.18f, h * 0.035f), r)
            drawCircle(c.success, radius = h * 0.025f, center = card + Offset(w * 0.04f, h * 0.34f))

            // Fileira de tiles, o primeiro em foco.
            val tileW = w * 0.2f
            val tileH = h * 0.22f
            val y = h * 0.68f
            for (i in 0 until 4) {
                val x = x0 + i * (tileW + w * 0.03f)
                drawRoundRect(c.covers[(i * 3 + 1) % c.covers.size], Offset(x, y), Size(tileW, tileH), CornerRadius(3.dp.toPx()))
            }
            focusRing(c.accent, Offset(x0, y), Size(tileW, tileH))
        }
    }
}

private fun DrawScope.focusRing(color: Color, topLeft: Offset, size: Size) {
    val gap = 2.dp.toPx()
    drawRoundRect(
        color,
        topLeft - Offset(gap, gap),
        Size(size.width + gap * 2, size.height + gap * 2),
        CornerRadius(4.dp.toPx()),
        style = Stroke(1.5.dp.toPx()),
    )
}

/**
 * Prévia do editor, com texto de verdade: a biblioteca em miniatura e um
 * cartão de detalhes. Não é interativa.
 */
@Composable
fun PalettePreview(palette: Palette, modifier: Modifier = Modifier) {
    WithPalette(palette) {
        val c = AcTheme.colors
        val t = AcTheme.type
        val shape = AcTheme.shapes.medium
        Box(
            modifier
                .clip(shape)
                .background(c.background)
                .border(1.dp, c.line, shape),
        ) {
            Row(Modifier.fillMaxHeight()) {
                // Trilho
                Column(
                    Modifier.width(44.dp).fillMaxHeight().padding(vertical = 14.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    RailIcon(AcIcons.Library, active = true)
                    RailIcon(AcIcons.Cores, active = false)
                    RailIcon(AcIcons.Palette, active = false)
                }
                Column(Modifier.padding(top = 16.dp, end = 12.dp).weight(1f)) {
                    Text(
                        stringResource(R.string.theme_preview_meta).uppercase(),
                        style = t.overline.copy(fontSize = 9.sp, letterSpacing = 1.sp),
                        color = c.textSecondary,
                        maxLines = 1,
                    )
                    Text(
                        stringResource(R.string.theme_preview_game),
                        style = t.title.copy(fontSize = 18.sp, lineHeight = 22.sp),
                        color = c.text,
                        maxLines = 1,
                    )
                    Text("mGBA", style = t.caption.copy(fontSize = 10.sp), color = c.textMuted)
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        MiniButton(stringResource(R.string.action_play), c.accent, c.onAccent)
                        MiniButton(stringResource(R.string.action_details), c.ghost, c.text)
                    }
                    Spacer(Modifier.weight(1f))
                    Text(stringResource(R.string.row_recent), style = t.label.copy(fontSize = 11.sp), color = c.text)
                    Spacer(Modifier.height(6.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(start = 3.dp, bottom = 14.dp)) {
                        for (i in 0 until 4) {
                            Box(
                                Modifier
                                    .size(64.dp, 36.dp)
                                    .then(
                                        if (i == 0) {
                                            Modifier.drawWithContent {
                                                drawContent()
                                                focusRing(c.accent, Offset.Zero, size)
                                            }
                                        } else {
                                            Modifier
                                        },
                                    )
                                    .background(c.covers[(i * 3 + 1) % c.covers.size], RoundedCornerShape(6.dp)),
                            )
                        }
                    }
                }
            }
            DetailsCard(Modifier.align(Alignment.TopEnd).padding(top = 14.dp, end = 14.dp))
        }
    }
}

@Composable
private fun RailIcon(icon: ImageVector, active: Boolean) {
    val c = AcTheme.colors
    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        Icon(icon, contentDescription = null, tint = if (active) c.text else c.textMuted, modifier = Modifier.size(16.dp))
        if (active) {
            Box(
                Modifier
                    .align(Alignment.CenterStart)
                    .size(2.dp, 14.dp)
                    .background(c.accent, RoundedCornerShape(1.dp)),
            )
        }
    }
}

@Composable
private fun MiniButton(label: String, bg: Color, fg: Color) {
    Text(
        label,
        style = AcTheme.type.label.copy(fontSize = 10.sp),
        color = fg,
        modifier = Modifier
            .background(bg, RoundedCornerShape(5.dp))
            .padding(horizontal = 10.dp, vertical = 5.dp),
    )
}

/** Um pedaço de diálogo/cartão, pra mostrar `surface`, `line` e os textos de apoio. */
@Composable
private fun DetailsCard(modifier: Modifier = Modifier) {
    val c = AcTheme.colors
    val t = AcTheme.type
    val shape = RoundedCornerShape(8.dp)
    Column(
        modifier
            .width(128.dp)
            .background(c.surface, shape)
            .border(1.dp, c.line, shape)
            .padding(10.dp),
    ) {
        Text(stringResource(R.string.details_core), style = t.label.copy(fontSize = 11.sp), color = c.text)
        Text("mGBA 0.10", style = t.caption.copy(fontSize = 10.sp), color = c.textSecondary, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Spacer(Modifier.height(6.dp))
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Box(Modifier.size(5.dp).background(c.success, CircleShape))
            Text(stringResource(R.string.core_ready), style = t.caption.copy(fontSize = 10.sp), color = c.textMuted)
        }
        Spacer(Modifier.height(6.dp))
        Text(stringResource(R.string.action_remove), style = t.caption.copy(fontSize = 10.sp), color = c.danger, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
