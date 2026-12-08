package com.anyconsole.shell.ui.appearance

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.R
import com.anyconsole.shell.ui.components.AcButton
import com.anyconsole.shell.ui.components.AcButtonStyle
import com.anyconsole.shell.ui.components.AcIcons
import com.anyconsole.shell.ui.theme.AcTheme
import com.anyconsole.shell.ui.theme.Palette
import com.anyconsole.shell.ui.theme.PaletteIssue
import com.anyconsole.shell.ui.theme.PaletteMath
import com.anyconsole.shell.ui.theme.PaletteSlot
import kotlin.math.roundToInt

private const val NAME_MAX = 32

/**
 * Palette editor. The controls keep the theme in use (so they stay
 * readable even with a bad palette); only the preview uses the draft.
 *
 * @param initial starting point. With an empty id, it's a new palette.
 * @param defaultName name used if the field is left empty.
 */
@Composable
fun PaletteEditor(
    initial: Palette,
    defaultName: String,
    onSave: (Palette) -> Unit,
    onCancel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = AcTheme.colors
    var draft by remember { mutableStateOf(initial) }
    var name by remember { mutableStateOf(initial.name) }
    // Starts on the accent: it's the color almost everyone wants to change first.
    var slot by remember { mutableStateOf(PaletteSlot.Accent) }
    // Hue/saturation kept separately: in a gray, the color alone doesn't tell
    // what the hue was, and it would jump to red when changing brightness.
    var hsv by remember(slot) { mutableStateOf(PaletteMath.toHsv(draft[slot]).toList()) }
    var hex by remember(slot) { mutableStateOf(PaletteMath.toHex(draft[slot]).drop(1)) }

    fun setHsv(h: Float, s: Float, v: Float) {
        hsv = listOf(h, s, v)
        val color = PaletteMath.fromHsv(h, s, v)
        draft = draft.with(slot, color)
        hex = PaletteMath.toHex(color).drop(1)
    }

    val issues = PaletteMath.issues(draft)
    val canSave = issues.none { it.blocksSave }
    val firstFocus = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { firstFocus.requestFocus() } }
    BackHandler(onBack = onCancel)

    Row(
        modifier.fillMaxSize().padding(start = 24.dp, end = 24.dp, top = 24.dp, bottom = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(28.dp),
    ) {
        Column(Modifier.width(324.dp).fillMaxHeight().verticalScroll(rememberScrollState())) {
            Text(
                stringResource(if (initial.id.isEmpty()) R.string.editor_new_title else R.string.editor_edit_title).uppercase(),
                style = AcTheme.type.overline,
                color = c.textSecondary,
            )
            EditorGap(8.dp)
            AcTextField(
                value = name,
                onValueChange = { name = it.take(NAME_MAX) },
                placeholder = defaultName,
                modifier = Modifier.fillMaxWidth(),
            )
            EditorGap(14.dp)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                PaletteSlot.entries.forEach { s ->
                    SlotChip(
                        label = slotLabel(s),
                        color = Color(draft[s]),
                        selected = s == slot,
                        onClick = { slot = s },
                        modifier = if (s == PaletteSlot.Accent) Modifier.focusRequester(firstFocus) else Modifier,
                    )
                }
            }
            EditorGap(14.dp)

            val (h, s, v) = hsv
            ColorSlider(
                label = stringResource(R.string.editor_hue),
                value = h / 360f,
                onValueChange = { setHsv(it * 360f, s, v) },
                track = Brush.horizontalGradient((0..6).map { Color(PaletteMath.fromHsv(it * 60f, 1f, 1f)) }),
                thumb = Color(PaletteMath.fromHsv(h, 1f, 1f)),
                valueText = "${h.roundToInt()}°",
                step = 1f / 120f,
            )
            EditorGap(8.dp)
            ColorSlider(
                label = stringResource(R.string.editor_saturation),
                value = s,
                onValueChange = { setHsv(h, it, v) },
                track = Brush.horizontalGradient(listOf(Color(PaletteMath.fromHsv(h, 0f, v)), Color(PaletteMath.fromHsv(h, 1f, v)))),
                thumb = Color(draft[slot]),
                valueText = percent(s),
            )
            EditorGap(8.dp)
            ColorSlider(
                label = stringResource(R.string.editor_brightness),
                value = v,
                onValueChange = { setHsv(h, s, it) },
                track = Brush.horizontalGradient(listOf(Color.Black, Color(PaletteMath.fromHsv(h, s, 1f)))),
                thumb = Color(draft[slot]),
                valueText = percent(v),
            )
            EditorGap(14.dp)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(stringResource(R.string.editor_hex), style = AcTheme.type.caption, color = c.textSecondary, modifier = Modifier.width(78.dp))
                AcTextField(
                    value = hex,
                    onValueChange = { input ->
                        val clean = input.filter { it.digitToIntOrNull(16) != null }.take(6).uppercase()
                        hex = clean
                        if (clean.length == 6) {
                            PaletteMath.parseHex(clean)?.let { color ->
                                hsv = PaletteMath.toHsv(color).toList()
                                draft = draft.with(slot, color)
                            }
                        }
                    },
                    prefix = "#",
                    capitalization = KeyboardCapitalization.Characters,
                    modifier = Modifier.width(132.dp),
                )
            }
        }

        Column(Modifier.weight(1f).fillMaxHeight()) {
            Text(stringResource(R.string.editor_preview).uppercase(), style = AcTheme.type.overline, color = c.textSecondary)
            EditorGap(8.dp)
            PalettePreview(draft, Modifier.fillMaxWidth().weight(1f))
            EditorGap(10.dp)
            IssuesText(issues, Modifier.heightIn(min = 32.dp))
            EditorGap(10.dp)
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                AcButton(
                    stringResource(R.string.action_save),
                    icon = AcIcons.Check,
                    style = AcButtonStyle.Primary,
                    enabled = canSave,
                    onClick = { onSave(draft.copy(name = name.trim().ifEmpty { defaultName })) },
                )
                AcButton(stringResource(R.string.action_cancel), onClick = onCancel)
            }
        }
    }
}

@Composable
private fun slotLabel(s: PaletteSlot): String = stringResource(
    when (s) {
        PaletteSlot.Background -> R.string.slot_background
        PaletteSlot.Surface -> R.string.slot_surface
        PaletteSlot.Accent -> R.string.slot_accent
        PaletteSlot.Text -> R.string.slot_text
    },
)

/** What's wrong with the palette, or "good readability" when nothing is. */
@Composable
private fun IssuesText(issues: List<PaletteIssue>, modifier: Modifier = Modifier) {
    val c = AcTheme.colors
    Column(modifier) {
        if (issues.isEmpty()) {
            Text(stringResource(R.string.issue_none), style = AcTheme.type.caption, color = c.textSecondary)
        }
        issues.forEach { issue ->
            Text(
                stringResource(
                    when (issue) {
                        PaletteIssue.TextUnreadable -> R.string.issue_text_unreadable
                        PaletteIssue.TextLowContrast -> R.string.issue_text_low
                        PaletteIssue.FocusHardToSee -> R.string.issue_focus
                    },
                ),
                style = AcTheme.type.caption,
                color = if (issue.blocksSave) c.danger else c.textSecondary,
            )
        }
    }
}
