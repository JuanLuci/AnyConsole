package com.anyconsole.shell.ui.components

import android.graphics.BitmapFactory
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.ui.theme.AcColors
import com.anyconsole.shell.ui.theme.AcTheme
import kotlin.math.absoluteValue

/** Cor-base da capa gerada de um jogo: estável por título. */
fun coverColor(colors: AcColors, seed: String): Color =
    colors.covers[seed.hashCode().absoluteValue % colors.covers.size]

/**
 * Capa provisória enquanto não há arte real: cor fixa pelo título e duas
 * formas circulares cuja posição também sai do hash. Discreta de propósito.
 */
@Composable
fun GeneratedArt(seed: String, modifier: Modifier = Modifier) {
    val base = coverColor(AcTheme.colors, seed)
    val h = seed.hashCode()
    Canvas(modifier.clipToBounds()) {
        drawRect(base)
        val big = size.minDimension * (0.9f + ((h ushr 4) and 7) / 20f)
        val cx = size.width * (0.55f + ((h ushr 8) and 7) / 18f)
        val cy = size.height * (((h ushr 12) and 7) / 14f - 0.1f)
        drawCircle(lerp(base, Color.White, 0.10f), radius = big, center = Offset(cx, cy))
        drawCircle(
            lerp(base, Color.White, 0.20f),
            radius = big * 0.45f,
            center = Offset(cx - big * 0.55f, cy + big * 0.55f),
        )
    }
}

/**
 * A capa de verdade ([path], um arquivo em `files/covers`), lida fora da
 * interface; enquanto lê, ou sem capa, a gerada.
 */
@Composable
fun CoverImage(path: String?, seed: String, modifier: Modifier = Modifier) {
    val image by produceState<ImageBitmap?>(null, path) {
        value = path?.let { p ->
            withContext(Dispatchers.IO) { runCatching { BitmapFactory.decodeFile(p)?.asImageBitmap() }.getOrNull() }
        }
    }
    val img = image
    if (img != null) {
        Image(img, contentDescription = null, modifier = modifier, contentScale = ContentScale.Crop)
    } else {
        GeneratedArt(seed, modifier)
    }
}

@Composable
fun CoverArt(seed: String, consoleLabel: String, modifier: Modifier = Modifier, image: String? = null) {
    Box(modifier) {
        CoverImage(image, seed, Modifier.fillMaxSize())
        Text(
            consoleLabel,
            style = AcTheme.type.overline,
            color = Color.White.copy(alpha = 0.75f),
            modifier = Modifier
                .align(Alignment.BottomStart)
                .padding(10.dp),
        )
    }
}
