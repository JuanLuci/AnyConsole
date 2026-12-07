package com.anyconsole.shell.ui.library

import android.text.format.DateUtils
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.CoreInfo
import com.anyconsole.shell.R
import com.anyconsole.shell.library.Consoles
import com.anyconsole.shell.library.CoreMatch
import com.anyconsole.shell.library.Game
import com.anyconsole.shell.ui.components.AcButton
import com.anyconsole.shell.ui.components.AcButtonStyle
import com.anyconsole.shell.ui.components.AcIcons
import com.anyconsole.shell.ui.components.CoverArt
import com.anyconsole.shell.ui.components.FocusSurface
import com.anyconsole.shell.ui.components.CoverImage
import com.anyconsole.shell.ui.appearance.AcTextField
import com.anyconsole.shell.ui.theme.AcMotion
import com.anyconsole.shell.ui.theme.AcTheme

/** Uma fileira da biblioteca. O mesmo jogo pode aparecer em mais de uma. */
data class GameRow(val key: String, val title: String, val games: List<Game>)

/** Tile selecionado: fileira + jogo, pra não acender o mesmo jogo em duas fileiras. */
data class Selection(val rowKey: String, val gameId: String) {
    fun encode() = "$rowKey|$gameId"

    companion object {
        fun decode(s: String?): Selection? = s?.split('|', limit = 2)?.takeIf { it.size == 2 }?.let { Selection(it[0], it[1]) }
    }
}

fun buildRows(games: List<Game>, recentTitle: String, favoritesTitle: String = ""): List<GameRow> {
    val rows = mutableListOf<GameRow>()
    val recent = games.filter { it.lastPlayedAt != null }.sortedByDescending { it.lastPlayedAt }.take(12)
    if (recent.isNotEmpty()) rows += GameRow("recent", recentTitle, recent)
    val favorites = games.filter { it.favorite }.sortedBy { it.title.lowercase() }
    if (favorites.isNotEmpty()) rows += GameRow("favorites", favoritesTitle, favorites)
    games.groupBy { it.console }
        .map { (console, list) -> Consoles.get(console) to list }
        .sortedBy { it.first.fullName }
        .forEach { (info, list) -> rows += GameRow("console:${info.id}", info.fullName, list.sortedBy { it.title.lowercase() }) }
    return rows
}

/** Sem acento e em minúsculas, pra busca ("pokémon" acha "Pokemon"). */
fun searchKey(s: String): String =
    java.text.Normalizer.normalize(s, java.text.Normalizer.Form.NFD).replace(Regex("\\p{M}+"), "").lowercase()

/** [text] tem todas as palavras de [query] (sem acento, sem caixa); busca vazia não acha nada. */
fun searchMatches(query: String, text: String): Boolean {
    val words = searchKey(query).split(' ').filter { it.isNotBlank() }
    if (words.isEmpty()) return false
    val key = searchKey(text)
    return words.all { it in key }
}

/** Os jogos cujo nome, arquivo ou console tem todas as palavras de [query]. */
fun search(games: List<Game>, query: String): List<Game> = games
    .filter { g -> searchMatches(query, g.title + " " + g.fileName + " " + Consoles.get(g.console).shortName) }
    .sortedBy { it.title.lowercase() }

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun LibraryScreen(
    games: List<Game>,
    cores: List<CoreInfo>,
    selection: Selection?,
    onSelect: (Selection) -> Unit,
    onLaunch: (Game) -> Unit,
    onDetails: (Game) -> Unit,
    modifier: Modifier = Modifier,
    primaryFocus: FocusRequester? = null,
    /** Texto da busca; vazio mostra as fileiras normais. */
    query: String = "",
    onQuery: (String) -> Unit = {},
) {
    val recentTitle = stringResource(R.string.row_recent)
    val favoritesTitle = stringResource(R.string.row_favorites)
    val resultsTitle = stringResource(R.string.row_results)
    var searching by remember { mutableStateOf(query.isNotEmpty()) }
    // Tocou em Buscar: o campo já vem com o cursor (e o teclado), sem outro toque.
    val searchFocus = remember { FocusRequester() }
    var focusSearch by remember { mutableStateOf(false) }
    val rows = remember(games, recentTitle, query) {
        if (query.isBlank()) {
            buildRows(games, recentTitle, favoritesTitle)
        } else {
            listOf(GameRow("search", resultsTitle.format(query.trim()), search(games, query)))
        }
    }
    val effective = selection?.takeIf { s -> rows.any { r -> r.key == s.rowKey && r.games.any { it.id == s.gameId } } }
        ?: rows.firstOrNull()?.let { r -> Selection(r.key, r.games.first().id) }
    val hero = effective?.let { s -> games.firstOrNull { it.id == s.gameId } }
        ?: if (query.isNotBlank()) null else games.firstOrNull()

    Box(modifier.fillMaxSize()) {
        HeroArt(hero, Modifier.align(Alignment.TopEnd))
        Column(Modifier.fillMaxSize()) {
            HeroInfo(
                game = hero,
                core = hero?.let { CoreMatch.resolve(it, cores) },
                onPlay = { hero?.let(onLaunch) },
                onDetails = { hero?.let(onDetails) },
                onSearch = {
                    searching = !searching
                    if (!searching) onQuery("")
                    focusSearch = searching
                },
                primaryFocus = primaryFocus,
                modifier = Modifier.padding(start = 24.dp, top = 28.dp, end = 24.dp),
            )
            if (searching) {
                AcTextField(
                    query,
                    onQuery,
                    Modifier.padding(start = 24.dp, top = 12.dp).widthIn(max = 420.dp).fillMaxWidth().focusRequester(searchFocus),
                    placeholder = stringResource(R.string.search_hint),
                )
                LaunchedEffect(focusSearch) {
                    if (focusSearch) {
                        runCatching { searchFocus.requestFocus() }
                        focusSearch = false
                    }
                }
            }
            if (query.isNotBlank() && rows.all { it.games.isEmpty() }) {
                Text(
                    stringResource(R.string.search_none),
                    style = AcTheme.type.body,
                    color = AcTheme.colors.textSecondary,
                    modifier = Modifier.padding(start = 24.dp, top = 16.dp),
                )
            }
            Spacer(Modifier.height(12.dp))
            val rowSpec = LocalBringIntoViewSpec.current
            val headingPx = with(LocalDensity.current) { ROW_HEADING.toPx() }
            // Com o controle, a fileira em foco encosta no topo da lista: tile,
            // nome e título da fileira ficam sempre inteiros à vista.
            CompositionLocalProvider(LocalBringIntoViewSpec provides rowTopSpec(headingPx)) {
                LazyColumn(
                    Modifier.weight(1f),
                    contentPadding = PaddingValues(bottom = 16.dp),
                ) {
                    items(rows.filter { it.games.isNotEmpty() }, key = { it.key }) { row ->
                        // Dentro da fileira (horizontal), o comportamento padrão.
                        CompositionLocalProvider(LocalBringIntoViewSpec provides rowSpec) {
                            GameRowView(
                                modifier = Modifier,
                                row = row,
                                selection = effective,
                                onSelect = onSelect,
                                onLaunch = onLaunch,
                                onDetails = onDetails,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun HeroArt(game: Game?, modifier: Modifier = Modifier) {
    val bg = AcTheme.colors.background
    val height = (LocalConfiguration.current.screenHeightDp * 0.74f).dp
    Crossfade(
        targetState = game,
        animationSpec = tween(AcMotion.HERO_FADE_MS),
        label = "heroArt",
        modifier = modifier
            .fillMaxWidth(0.7f)
            .height(height)
            .drawWithContent {
                drawContent()
                // Fade da arte pro fundo: é o que dá leitura ao título sobre ela.
                drawRect(Brush.horizontalGradient(0f to bg, 0.35f to bg.copy(alpha = 0.55f), 0.7f to Color.Transparent))
                drawRect(Brush.verticalGradient(0.45f to Color.Transparent, 1f to bg))
            },
    ) { g ->
        if (g != null) CoverImage(g.cover, g.title, Modifier.fillMaxSize())
    }
}

@Composable
private fun HeroInfo(
    game: Game?,
    core: CoreInfo?,
    onPlay: () -> Unit,
    onDetails: () -> Unit,
    onSearch: () -> Unit,
    primaryFocus: FocusRequester?,
    modifier: Modifier = Modifier,
) {
    if (game == null) {
        // Busca sem resultado: o botão de buscar continua pra fechar.
        AcButton(stringResource(R.string.action_search), onClick = onSearch, modifier = modifier)
        return
    }
    val c = AcTheme.colors
    Column(modifier.fillMaxWidth(0.6f)) {
        AnimatedContent(
            targetState = game,
            transitionSpec = { fadeIn(tween(AcMotion.HERO_FADE_MS)) togetherWith fadeOut(tween(AcMotion.HERO_FADE_MS)) },
            contentKey = { it.id },
            label = "heroText",
        ) { g ->
            Column {
                Text(
                    "${Consoles.get(g.console).shortName} · ${playedLabel(g)}".uppercase(),
                    style = AcTheme.type.overline,
                    color = c.textSecondary,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    (if (g.favorite) "★ " else "") + g.title,
                    style = AcTheme.type.display,
                    color = c.text,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    core?.label ?: stringResource(R.string.hero_core_missing),
                    style = AcTheme.type.caption,
                    color = if (core != null) c.textSecondary else c.danger,
                )
            }
        }
        Spacer(Modifier.height(16.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            AcButton(
                stringResource(if (game.lastPlayedAt != null) R.string.action_continue else R.string.action_play),
                onClick = onPlay,
                icon = AcIcons.Play,
                style = AcButtonStyle.Primary,
                focusRequester = primaryFocus,
            )
            AcButton(stringResource(R.string.action_details), onClick = onDetails, icon = AcIcons.Info)
            AcButton(stringResource(R.string.action_search), onClick = onSearch)
        }
    }
}

@Composable
private fun playedLabel(game: Game): String {
    val t = game.lastPlayedAt ?: return stringResource(R.string.hero_never_played)
    if (System.currentTimeMillis() - t < DateUtils.MINUTE_IN_MILLIS) return stringResource(R.string.hero_played_now)
    val rel = DateUtils.getRelativeTimeSpanString(t, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS).toString()
    return stringResource(R.string.hero_played, rel.replaceFirstChar { it.lowercase() })
}

@Composable
private fun GameRowView(
    modifier: Modifier,
    row: GameRow,
    selection: Selection?,
    onSelect: (Selection) -> Unit,
    onLaunch: (Game) -> Unit,
    onDetails: (Game) -> Unit,
) {
    Column(modifier.padding(top = 4.dp)) {
        Text(row.title, style = AcTheme.type.heading, color = AcTheme.colors.text, modifier = Modifier.padding(horizontal = 24.dp))
        LazyRow(
            contentPadding = PaddingValues(horizontal = 24.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            items(row.games, key = { it.id }) { game ->
                val sel = Selection(row.key, game.id)
                GameTile(
                    game = game,
                    selected = selection == sel,
                    onFocused = { onSelect(sel) },
                    onClick = { if (selection == sel) onLaunch(game) else onSelect(sel) },
                    onDetails = { onDetails(game) },
                )
            }
        }
    }
}

@Composable
private fun GameTile(
    game: Game,
    selected: Boolean,
    onFocused: () -> Unit,
    onClick: () -> Unit,
    onDetails: () -> Unit,
) {
    val shape = AcTheme.shapes.medium
    Column(Modifier.width(TILE_W)) {
        FocusSurface(
            onClick = onClick,
            selected = selected,
            onFocused = onFocused,
            onSecondary = onDetails,
            cornerRadius = 12.dp,
        ) {
            CoverArt(
                seed = game.title,
                consoleLabel = Consoles.get(game.console).shortName,
                modifier = Modifier.size(TILE_W, TILE_H).clip(shape),
                image = game.cover,
            )
        }
        Spacer(Modifier.height(10.dp))
        Text(
            game.title,
            style = AcTheme.type.caption,
            color = if (selected) AcTheme.colors.text else AcTheme.colors.textSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Alinha o topo do tile em foco a [headingPx] do topo da lista (espaço do título da fileira). */
@OptIn(ExperimentalFoundationApi::class)
private fun rowTopSpec(headingPx: Float) = object : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float = offset - headingPx
}

/** Do topo da fileira ao topo do tile: padding 4 + título 20 + padding da LazyRow 12. */
private val ROW_HEADING = 36.dp

private val TILE_W = 176.dp
private val TILE_H = 99.dp
