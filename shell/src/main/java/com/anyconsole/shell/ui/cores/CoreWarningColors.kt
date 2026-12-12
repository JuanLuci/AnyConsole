package com.anyconsole.shell.ui.cores

import androidx.compose.ui.graphics.Color
import com.anyconsole.shell.store.CoreWarning
import com.anyconsole.shell.ui.theme.AcColors

/**
 * Color of a warning's label on the store card. Theme tokens only, so it
 * follows the palette; CoreWarningsTest checks it stays readable on the card.
 */
internal fun AcColors.warning(w: CoreWarning): Color = when (w) {
    CoreWarning.EXPERIMENTAL -> danger
    CoreWarning.HEAVY -> textSecondary
}
