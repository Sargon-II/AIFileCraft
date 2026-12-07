package com.stargate.reader.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import kotlinx.coroutines.launch
import kotlin.math.roundToInt
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Virtualized full-file viewer for large JSON / text files (20+ MB) using Jetpack Compose LazyColumn.
 * Renders only visible lines on screen so the entire file is browsable and searchable without OOM.
 */
@Composable
fun LargeTextViewer(
    text: String,
    theme: ReaderThemeMode,
    fontSizePx: Int,
    noWrap: Boolean,
    searchQuery: String,
    activeMatchIndex: Int,
    onSearchCountChanged: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val lines = remember(text) { text.lines() }
    val listState = rememberLazyListState()
    val scope = rememberCoroutineScope()
    var matchLineIndices by remember { mutableStateOf<List<Int>>(emptyList()) }

    LaunchedEffect(lines, searchQuery) {
        val q = searchQuery.trim()
        if (q.isEmpty()) {
            matchLineIndices = emptyList()
            onSearchCountChanged(0)
        } else {
            val hits = withContext(Dispatchers.Default) {
                val out = mutableListOf<Int>()
                lines.forEachIndexed { idx, line ->
                    if (line.contains(q, ignoreCase = true)) {
                        out.add(idx)
                    }
                }
                out
            }
            matchLineIndices = hits
            onSearchCountChanged(hits.size)
        }
    }

    LaunchedEffect(activeMatchIndex, matchLineIndices) {
        if (matchLineIndices.isNotEmpty()) {
            val safe = ((activeMatchIndex % matchLineIndices.size) + matchLineIndices.size) % matchLineIndices.size
            listState.scrollToItem(matchLineIndices[safe])
        }
    }

    val bg = when (theme) {
        ReaderThemeMode.LIGHT -> Color(0xFFFFFFFF)
        ReaderThemeMode.SEPIA -> Color(0xFFF6EEDB)
        ReaderThemeMode.DARK -> Color(0xFF121417)
    }
    val fg = when (theme) {
        ReaderThemeMode.LIGHT -> Color(0xFF1B1D21)
        ReaderThemeMode.SEPIA -> Color(0xFF3B2F1E)
        ReaderThemeMode.DARK -> Color(0xFFE4E7EC)
    }
    val lnColor = when (theme) {
        ReaderThemeMode.DARK -> Color(0xFF6B7280)
        else -> Color(0xFF94A3B8)
    }
    val highlightBg = if (theme == ReaderThemeMode.DARK) Color(0xFF854D0E) else Color(0xFFFDE047)
    val fontSize = (fontSizePx * 0.78f).coerceIn(11f, 24f).sp
    val q = searchQuery.trim()

    val hScroll = rememberScrollState()
    val listModifier = if (noWrap) {
        Modifier.fillMaxSize().horizontalScroll(hScroll).padding(horizontal = 8.dp, vertical = 6.dp)
    } else {
        Modifier.fillMaxSize().padding(horizontal = 8.dp, vertical = 6.dp)
    }

    Box(modifier = modifier.fillMaxSize().background(bg)) {
        LazyColumn(
            state = listState,
            modifier = listModifier,
        ) {
            itemsIndexed(lines) { index, line ->
                Row(modifier = Modifier.fillMaxWidth().padding(vertical = 1.dp)) {
                    Text(
                        text = "${index + 1}",
                        color = lnColor,
                        fontFamily = FontFamily.Monospace,
                        fontSize = fontSize,
                        modifier = Modifier.widthIn(min = 44.dp).padding(end = 8.dp),
                    )
                    val displayLine = if (line.length > 4000) line.take(4000) + "..." else line
                    if (q.isNotEmpty() && displayLine.contains(q, ignoreCase = true)) {
                        val annotated = buildAnnotatedString {
                            var cur = 0
                            val lowerLine = displayLine.lowercase()
                            val lowerQ = q.lowercase()
                            while (cur < displayLine.length) {
                                val found = lowerLine.indexOf(lowerQ, cur)
                                if (found < 0) {
                                    append(displayLine.substring(cur))
                                    break
                                }
                                if (found > cur) append(displayLine.substring(cur, found))
                                withStyle(SpanStyle(background = highlightBg)) {
                                    append(displayLine.substring(found, found + q.length))
                                }
                                cur = found + q.length
                            }
                        }
                        Text(
                            text = annotated,
                            color = fg,
                            softWrap = !noWrap,
                            fontFamily = FontFamily.Monospace,
                            fontSize = fontSize,
                        )
                    } else {
                        Text(
                            text = displayLine,
                            color = fg,
                            softWrap = !noWrap,
                            fontFamily = FontFamily.Monospace,
                            fontSize = fontSize,
                        )
                    }
                }
            }
        }

        val totalLines = lines.size.coerceAtLeast(1)
        val frac = (listState.firstVisibleItemIndex.toFloat() / (totalLines - 1).coerceAtLeast(1).toFloat()).coerceIn(0f, 1f)
        FastEdgeScrollbar(
            fraction = frac,
            isScrolling = listState.isScrollInProgress,
            labelProvider = { f -> "Стр. ${(f * totalLines).roundToInt().coerceIn(1, totalLines)}" },
            onScrub = { f ->
                val target = (f * (totalLines - 1)).roundToInt().coerceIn(0, totalLines - 1)
                scope.launch { listState.scrollToItem(target) }
            },
        )
    }
}
