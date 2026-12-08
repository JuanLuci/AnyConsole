package com.anyconsole.shell.ui.library

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat
import com.anyconsole.shell.MainActivity
import com.anyconsole.shell.library.Game
import kotlin.math.absoluteValue

/** Home screen shortcut to a game: opens the app straight into the game. */
object Shortcuts {

    /** [MainActivity] extra: id of the game to open. */
    const val EXTRA_GAME = "com.anyconsole.extra.LAUNCH_GAME"

    /** Asks the launcher to pin the shortcut; false if it doesn't accept shortcuts. */
    fun pin(context: Context, game: Game): Boolean {
        if (!ShortcutManagerCompat.isRequestPinShortcutSupported(context)) return false
        val intent = Intent(context, MainActivity::class.java)
            .setAction(Intent.ACTION_VIEW)
            .putExtra(EXTRA_GAME, game.id)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        val info = ShortcutInfoCompat.Builder(context, "game:" + game.id.hashCode())
            .setShortLabel(game.title.take(24))
            .setLongLabel(game.title)
            .setIcon(IconCompat.createWithAdaptiveBitmap(icon(game)))
            .setIntent(intent)
            .build()
        return ShortcutManagerCompat.requestPinShortcut(context, info, null)
    }

    /** The cover cropped to a square; with no cover, the initial on a background colored by the name. */
    private fun icon(game: Game): Bitmap {
        val size = 432
        val out = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(out)
        val cover = game.cover?.let { runCatching { BitmapFactory.decodeFile(it) }.getOrNull() }
        if (cover != null) {
            val side = minOf(cover.width, cover.height)
            val src = android.graphics.Rect((cover.width - side) / 2, (cover.height - side) / 2, (cover.width + side) / 2, (cover.height + side) / 2)
            canvas.drawBitmap(cover, src, android.graphics.Rect(0, 0, size, size), Paint(Paint.FILTER_BITMAP_FLAG))
            cover.recycle()
            return out
        }
        canvas.drawColor(COLORS[game.title.hashCode().absoluteValue % COLORS.size])
        val text = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = 0xFFFFFFFF.toInt()
            textSize = size * 0.42f
            textAlign = Paint.Align.CENTER
            isFakeBoldText = true
        }
        val letter = game.title.firstOrNull { it.isLetterOrDigit() }?.uppercase() ?: "?"
        canvas.drawText(letter, size / 2f, size / 2f - (text.ascent() + text.descent()) / 2, text)
        return out
    }

    private val COLORS = intArrayOf(
        0xFF3F51B5.toInt(), 0xFF00897B.toInt(), 0xFF8E24AA.toInt(), 0xFFD84315.toInt(),
        0xFF2E7D32.toInt(), 0xFF1565C0.toInt(), 0xFFC62828.toInt(), 0xFF6D4C41.toInt(),
    )
}
