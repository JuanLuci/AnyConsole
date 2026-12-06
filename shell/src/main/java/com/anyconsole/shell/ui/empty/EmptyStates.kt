package com.anyconsole.shell.ui.empty

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.R
import com.anyconsole.shell.ui.components.AcButton
import com.anyconsole.shell.ui.components.AcButtonStyle
import com.anyconsole.shell.ui.components.AcIcons
import com.anyconsole.shell.ui.theme.AcTheme

@Composable
fun NoCoresState(
    onRescan: () -> Unit,
    modifier: Modifier = Modifier,
    primaryFocus: FocusRequester? = null,
    /** Versão GitHub: leva pra loja de cores, no lugar de procurar de novo. */
    onDownload: (() -> Unit)? = null,
) {
    EmptyLayout(
        primaryFocus = primaryFocus,
        title = stringResource(R.string.empty_no_cores_title),
        body = stringResource(if (onDownload != null) R.string.store_empty_body else R.string.empty_no_cores_body),
        modifier = modifier,
    ) { fr ->
        if (onDownload != null) {
            AcButton(
                stringResource(R.string.store_title),
                onClick = onDownload,
                icon = AcIcons.Cores,
                style = AcButtonStyle.Primary,
                focusRequester = fr,
            )
        } else {
            AcButton(
                stringResource(R.string.action_rescan),
                onClick = onRescan,
                icon = AcIcons.Refresh,
                style = AcButtonStyle.Primary,
                focusRequester = fr,
            )
        }
    }
}

@Composable
fun NoGamesState(
    extensions: String,
    onAdd: () -> Unit,
    onAddFolder: () -> Unit,
    modifier: Modifier = Modifier,
    primaryFocus: FocusRequester? = null,
) {
    EmptyLayout(
        primaryFocus = primaryFocus,
        title = stringResource(R.string.empty_no_games_title),
        body = stringResource(R.string.empty_no_games_body, extensions),
        modifier = modifier,
    ) { fr ->
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            AcButton(
                stringResource(R.string.action_add_game),
                onClick = onAdd,
                icon = AcIcons.Add,
                style = AcButtonStyle.Primary,
                focusRequester = fr,
            )
            AcButton(
                stringResource(R.string.action_add_folder),
                onClick = onAddFolder,
                icon = AcIcons.Folder,
                style = AcButtonStyle.Secondary,
            )
        }
    }
}

@Composable
private fun EmptyLayout(
    primaryFocus: FocusRequester?,
    title: String,
    body: String,
    modifier: Modifier = Modifier,
    action: @Composable (FocusRequester) -> Unit,
) {
    val focus = primaryFocus ?: remember { FocusRequester() }
    // Entrada única: a ilustração e o texto sobem juntos, uma vez.
    val enter = remember { Animatable(0f) }
    LaunchedEffect(Unit) {
        enter.animateTo(1f, tween(420))
    }

    Box(modifier.fillMaxSize().padding(horizontal = 48.dp), contentAlignment = Alignment.Center) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(48.dp),
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.graphicsLayer {
                alpha = enter.value
                translationY = (1f - enter.value) * 24.dp.toPx()
            },
        ) {
            ConsolesIllustration(Modifier.size(width = 220.dp, height = 170.dp))
            Column(Modifier.widthIn(max = 380.dp)) {
                Text(title, style = AcTheme.type.title, color = AcTheme.colors.text)
                Spacer(Modifier.height(8.dp))
                Text(body, style = AcTheme.type.body, color = AcTheme.colors.textSecondary)
                Spacer(Modifier.height(24.dp))
                action(focus)
            }
        }
    }
}

/**
 * Três formas em contorno, sobrepostas: cartucho, disco e portátil. Só traço,
 * na cor das linhas, com o portátil (o "aparelho" do usuário) em destaque.
 */
@Composable
fun ConsolesIllustration(modifier: Modifier = Modifier) {
    val muted = AcTheme.colors.textMuted
    val accent = AcTheme.colors.accent
    val bg = AcTheme.colors.background
    Canvas(modifier) {
        val u = size.minDimension / 170f
        val stroke = Stroke(width = 2f * u, cap = StrokeCap.Round)

        // Disco, atrás à direita.
        val discC = Offset(150f * u, 70f * u)
        drawCircle(bg, 58f * u, discC)
        drawCircle(muted, 58f * u, discC, style = stroke)
        drawCircle(muted, 14f * u, discC, style = stroke)
        drawArc(muted, -60f, 50f, false, Offset(discC.x - 40f * u, discC.y - 40f * u), Size(80f * u, 80f * u), style = stroke)

        // Cartucho, inclinado à esquerda.
        rotate(-10f, pivot = Offset(55f * u, 80f * u)) {
            translate(14f * u, 22f * u) { cartridge(muted, bg, u, stroke) }
        }

        // Portátil, na frente.
        translate(62f * u, 88f * u) { handheld(accent, bg, u, stroke) }
    }
}

private fun DrawScope.cartridge(line: Color, fill: Color, u: Float, stroke: Stroke) {
    val w = 78f * u
    val h = 92f * u
    val notch = 12f * u
    val p = Path().apply {
        moveTo(0f, 0f); lineTo(w - notch, 0f); lineTo(w, notch); lineTo(w, h); lineTo(0f, h); close()
    }
    drawPath(p, fill)
    drawPath(p, line, style = stroke)
    drawRoundRect(line, Offset(10f * u, 22f * u), Size(w - 20f * u, 46f * u), CornerRadius(4f * u), style = stroke)
    for (i in 0 until 5) {
        val x = 14f * u + i * 12f * u
        drawLine(line, Offset(x, h - 10f * u), Offset(x, h - 4f * u), stroke.width, StrokeCap.Round)
    }
}

private fun DrawScope.handheld(line: Color, fill: Color, u: Float, stroke: Stroke) {
    val w = 118f * u
    val h = 66f * u
    drawRoundRect(fill, Offset.Zero, Size(w, h), CornerRadius(16f * u))
    drawRoundRect(line, Offset.Zero, Size(w, h), CornerRadius(16f * u), style = stroke)
    drawRoundRect(line, Offset(32f * u, 10f * u), Size(54f * u, 46f * u), CornerRadius(4f * u), style = stroke)
    // D-pad
    val d = Offset(16f * u, h / 2)
    drawLine(line, Offset(d.x - 7f * u, d.y), Offset(d.x + 7f * u, d.y), stroke.width, StrokeCap.Round)
    drawLine(line, Offset(d.x, d.y - 7f * u), Offset(d.x, d.y + 7f * u), stroke.width, StrokeCap.Round)
    // Botões
    drawCircle(line, 3.5f * u, Offset(w - 20f * u, h / 2 - 6f * u), style = stroke)
    drawCircle(line, 3.5f * u, Offset(w - 11f * u, h / 2 + 4f * u), style = stroke)
}
