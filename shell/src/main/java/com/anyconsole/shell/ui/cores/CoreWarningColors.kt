package com.anyconsole.shell.ui.cores

import androidx.compose.ui.graphics.Color
import com.anyconsole.shell.store.CoreWarning
import com.anyconsole.shell.ui.theme.AcColors

/**
 * Color of a warning's label on the store card. Not danger: nothing is wrong
 * yet, and danger means errors and removing things. The label's words carry
 * the difference. CoreWarningsTest checks it stays readable on the card.
 */
internal fun AcColors.warning(w: CoreWarning): Color = when (w) {
    CoreWarning.EXPERIMENTAL -> text
    CoreWarning.HEAVY -> textSecondary
}
