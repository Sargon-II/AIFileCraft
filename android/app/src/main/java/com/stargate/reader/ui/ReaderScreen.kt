package com.stargate.reader.ui

import android.os.ParcelFileDescriptor
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.filled.BookmarkAdd
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Code
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.Image
import androidx.compose.material.icons.filled.Palette
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.AssistChip
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Slider
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Switch
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.stargate.reader.data.DjvuPageSession
import com.stargate.reader.data.LoadedDocument
import com.stargate.reader.data.PdfPageSession
import com.stargate.reader.data.isEditable
import com.stargate.reader.data.isScanFormat
import com.stargate.reader.data.label
import kotlinx.coroutines.launch
import uniffi.stargate_reader_core.DocFormat
import uniffi.stargate_reader_core.SearchMatch
import uniffi.stargate_reader_core.renderEditablePreview
import uniffi.stargate_reader_core.searchPdfBytes
import uniffi.stargate_reader_core.searchText

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ReaderScreen(
    document: LoadedDocument,
    initialPage: Int,
    initialScrollY: Float,
    onBack: () -> Unit,
    onProgressChanged: (page: Int, scrollY: Float, totalPages: Int) -> Unit,
    onAddBookmark: (pageOrSection: Int, label: String) -> Unit,
    onSaveEditable: suspend (String) -> Unit,
    onChangeEncoding: (String?) -> Unit = {},
) {
    val context = LocalContext.current
    val s = LocalAppStrings.current
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }

    val parsed = document.parsed
    val fmt = parsed.format

    var currentPage by remember(document.uri) { mutableIntStateOf(initialPage.coerceAtLeast(0)) }
    var totalPages by remember(document.uri) { mutableIntStateOf(parsed.pageCount.toInt().coerceAtLeast(1)) }
    var currentScrollY by remember(document.uri) { mutableFloatStateOf(initialScrollY) }

    // Editable state (MD, JSON, LaTeX, Mermaid, SVG)
    var editMode by remember(document.uri) { mutableStateOf(false) }
    var svgCodeMode by remember(document.uri) { mutableStateOf(false) }
    var editableSource by remember(document.uri, document.parsed) { mutableStateOf(parsed.editableSource ?: "") }
    var activeHtmlBody by remember(document.uri, document.parsed) { mutableStateOf(parsed.htmlBody) }

    // Search state
    var showSearch by remember { mutableStateOf(false) }
    var searchQuery by remember { mutableStateOf("") }
    var scanMatches by remember { mutableStateOf<List<SearchMatch>>(emptyList()) }
    var webSearchCount by remember { mutableIntStateOf(0) }
    var activeMatchIdx by remember { mutableIntStateOf(0) }

    // Drawers / sheets
    var showToc by remember { mutableStateOf(false) }
    var showSettings by remember { mutableStateOf(false) }
    var anchorToScroll by remember { mutableStateOf<String?>(null) }

    // Typography & scan options
    var themeMode by remember { mutableStateOf(ReaderThemeMode.LIGHT) }
    var fontSizePx by remember { mutableIntStateOf(18) }
    var lineHeight by remember { mutableFloatStateOf(1.65f) }
    var marginPx by remember { mutableIntStateOf(20) }
    var noWrap by remember { mutableStateOf(false) }
    var selectedEncoding by remember(document.uri) { mutableStateOf<String?>(null) }
    var scanOptions by remember { mutableStateOf(ScanViewOptions()) }
    var svgBgMode by remember { mutableStateOf("light") }

    // Native PDF / DjVu page sessions
    val pdfSession = remember(document.uri, fmt) {
        if (fmt == DocFormat.PDF) {
            val pfd: ParcelFileDescriptor? = context.contentResolver.openFileDescriptor(document.uri, "r")
            pfd?.let { PdfPageSession(it) }
        } else null
    }
    val djvuSession = remember(document.uri, fmt) {
        if (fmt == DocFormat.DJVU) DjvuPageSession(context, document.rawBytes) else null
    }

    LaunchedEffect(pdfSession) {
        if (pdfSession != null) {
            totalPages = pdfSession.pageCount.coerceAtLeast(1)
        }
    }

    DisposableEffect(pdfSession, djvuSession) {
        onDispose {
            pdfSession?.close()
            djvuSession?.close()
        }
    }

    // Recompute search matches for scan/plain-text formats
    LaunchedEffect(searchQuery, fmt, document.uri) {
        activeMatchIdx = 0
        if (searchQuery.isBlank()) {
            scanMatches = emptyList()
        } else if (fmt == DocFormat.PDF) {
            scanMatches = searchPdfBytes(document.rawBytes, searchQuery, 80u)
        } else if (fmt == DocFormat.DJVU) {
            scanMatches = searchText(parsed.plainText, searchQuery, 80u)
        }
    }

    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
        val isTablet = maxWidth >= 600.dp

        // Auto-enable tablet defaults once when opening on wide screens
        LaunchedEffect(isTablet, document.uri) {
            if (isTablet) {
                scanOptions = scanOptions.copy(twoPageSpread = true, tapZones = true)
            }
        }

        Scaffold(
            snackbarHost = { SnackbarHost(snackbarHostState) },
            topBar = {
                Column {
                    TopAppBar(
                        navigationIcon = {
                            IconButton(onClick = onBack) {
                                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Назад")
                            }
                        },
                        title = {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Text(
                                    parsed.title,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f, fill = false),
                                )
                                AssistChip(onClick = {}, label = { Text(fmt.label()) })
                            }
                        },
                        actions = {
                            IconButton(onClick = { showSearch = !showSearch }) {
                                Icon(Icons.Default.Search, contentDescription = s.search)
                            }
                            if (parsed.toc.isNotEmpty()) {
                                IconButton(onClick = { showToc = true }) {
                                    Icon(Icons.AutoMirrored.Filled.List, contentDescription = s.toc)
                                }
                            }
                            IconButton(
                                onClick = {
                                    val label = "${parsed.title} · ${s.pageShort} ${currentPage + 1}"
                                    onAddBookmark(currentPage, label)
                                    scope.launch { snackbarHostState.showSnackbar(s.bookmarkAdded) }
                                },
                            ) {
                                Icon(Icons.Default.BookmarkAdd, contentDescription = s.addBookmark)
                            }

                            if (fmt == DocFormat.SVG) {
                                if (!svgCodeMode) {
                                    IconButton(
                                        onClick = {
                                            svgBgMode = when (svgBgMode) {
                                                "light" -> "dark"
                                                "dark" -> "checker"
                                                else -> "light"
                                            }
                                        },
                                    ) {
                                        Icon(Icons.Default.Palette, contentDescription = "Фон SVG")
                                    }
                                }
                                IconButton(
                                    onClick = {
                                        if (svgCodeMode) {
                                            runCatching { renderEditablePreview(DocFormat.SVG, editableSource) }
                                                .onSuccess { activeHtmlBody = it }
                                        }
                                        svgCodeMode = !svgCodeMode
                                    },
                                ) {
                                    Icon(
                                        if (svgCodeMode) Icons.Default.Image else Icons.Default.Code,
                                        contentDescription = "SVG Картинка / Код",
                                    )
                                }
                            } else if (fmt.isEditable()) {
                                IconButton(
                                    onClick = {
                                        if (!editMode && editableSource.length > 1_500_000) {
                                            scope.launch {
                                                snackbarHostState.showSnackbar(s.largeFileEditBlocked)
                                            }
                                            return@IconButton
                                        }
                                        if (editMode) {
                                            runCatching { renderEditablePreview(fmt, editableSource) }
                                                .onSuccess { activeHtmlBody = it }
                                        }
                                        editMode = !editMode
                                    },
                                ) {
                                    Icon(Icons.Default.Edit, contentDescription = "Редактировать")
                                }
                            }

                            IconButton(onClick = { showSettings = true }) {
                                Icon(Icons.Default.Settings, contentDescription = "Настройки")
                            }
                        },
                    )

                    if (showSearch) {
                        SearchBarRow(
                            query = searchQuery,
                            onQueryChange = { searchQuery = it },
                            matchCount = if (fmt.isScanFormat()) scanMatches.size else webSearchCount,
                            activeIdx = activeMatchIdx,
                            onPrev = {
                                val count = if (fmt.isScanFormat()) scanMatches.size else webSearchCount
                                if (count > 0) {
                                    activeMatchIdx = (activeMatchIdx - 1 + count) % count
                                    if (fmt == DocFormat.PDF) {
                                        currentPage = scanMatches[activeMatchIdx].pageOrSection.toInt()
                                    }
                                }
                            },
                            onNext = {
                                val count = if (fmt.isScanFormat()) scanMatches.size else webSearchCount
                                if (count > 0) {
                                    activeMatchIdx = (activeMatchIdx + 1) % count
                                    if (fmt == DocFormat.PDF) {
                                        currentPage = scanMatches[activeMatchIdx].pageOrSection.toInt()
                                    }
                                }
                            },
                            onClose = {
                                showSearch = false
                                searchQuery = ""
                            },
                        )
                    }
                }
            },
        ) { padding ->
            val contentModifier = Modifier
                .fillMaxSize()
                .padding(padding)

            Column(modifier = contentModifier) {
                if (parsed.warnings.isNotEmpty() && !editMode) {
                    Surface(
                        color = MaterialTheme.colorScheme.tertiaryContainer,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(
                            text = parsed.warnings.joinToString("\n"),
                            color = MaterialTheme.colorScheme.onTertiaryContainer,
                            style = MaterialTheme.typography.bodySmall,
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                        )
                    }
                }
                Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                    val innerMod = Modifier.fillMaxSize()
                    when {
                        (fmt == DocFormat.SVG && svgCodeMode) || (fmt.isEditable() && editMode) -> {
                            SourceEditorPanel(
                                format = fmt,
                                source = editableSource,
                                onSourceChange = { editableSource = it },
                                onSave = { newText ->
                                    scope.launch {
                                        runCatching {
                                            onSaveEditable(newText)
                                            activeHtmlBody = renderEditablePreview(fmt, newText)
                                        }.onSuccess {
                                            snackbarHostState.showSnackbar(s.fileSaved)
                                        }.onFailure { err ->
                                            snackbarHostState.showSnackbar("${s.saveError}: ${err.message}")
                                        }
                                    }
                                },
                                isTablet = isTablet,
                                theme = themeMode,
                                fontSizePx = fontSizePx,
                                lineHeight = lineHeight,
                                marginPx = marginPx,
                                modifier = innerMod,
                            )
                        }

                        fmt.isScanFormat() -> {
                            ScanViewer(
                                pageIndex = currentPage,
                                pageCount = totalPages,
                                options = scanOptions,
                                onOptionsChange = { scanOptions = it },
                                renderPage = { idx ->
                                    when (fmt) {
                                        DocFormat.PDF -> {
                                            val targetW = if (scanOptions.scrollMode) {
                                                if (isTablet) 1280 else 960
                                            } else {
                                                if (isTablet) 1600 else 1150
                                            }
                                            pdfSession?.renderPage(idx, targetW)
                                                ?: throw IllegalStateException("PDF renderer unavailable")
                                        }
                                        DocFormat.DJVU -> djvuSession?.renderPage(idx)
                                            ?: throw IllegalStateException("DjVu renderer unavailable")
                                        else -> throw IllegalStateException("Unsupported scan format")
                                    }
                                },
                                onPageChange = { next ->
                                    currentPage = next
                                    onProgressChanged(next, 0f, totalPages)
                                },
                                modifier = innerMod,
                            )
                        }

                        (activeHtmlBody.isEmpty() && parsed.plainText.isNotEmpty()) -> {
                            LargeTextViewer(
                                text = parsed.plainText,
                                theme = themeMode,
                                fontSizePx = fontSizePx,
                                noWrap = noWrap,
                                searchQuery = searchQuery,
                                activeMatchIndex = activeMatchIdx,
                                onSearchCountChanged = { webSearchCount = it },
                                modifier = innerMod,
                            )
                        }

                        else -> {
                            ReflowWebViewer(
                                htmlBody = activeHtmlBody,
                                theme = themeMode,
                                fontSizePx = fontSizePx,
                                lineHeight = lineHeight,
                                marginPx = marginPx,
                                searchQuery = searchQuery,
                                activeMatchIndex = activeMatchIdx,
                                anchorToScroll = anchorToScroll,
                                initialScrollY = currentScrollY,
                                svgBgMode = svgBgMode,
                                noWrap = noWrap,
                                onSearchCountChanged = { webSearchCount = it },
                                onScrollChanged = { y ->
                                    currentScrollY = y
                                    onProgressChanged(currentPage, y, totalPages)
                                },
                                modifier = innerMod,
                            )
                        }
                    }
                }
            }
        }

        if (showToc) {
            ModalBottomSheet(onDismissRequest = { showToc = false }) {
                Text(
                    s.tocTitle,
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp),
                )
                HorizontalDivider()
                LazyColumn(modifier = Modifier.fillMaxWidth().padding(bottom = 24.dp)) {
                    items(parsed.toc) { item ->
                        Text(
                            text = item.title,
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    showToc = false
                                    if (fmt.isScanFormat()) {
                                        val p = (item.anchor.toIntOrNull() ?: 1) - 1
                                        currentPage = p.coerceIn(0, totalPages - 1)
                                        onProgressChanged(currentPage, 0f, totalPages)
                                    } else {
                                        anchorToScroll = item.anchor
                                    }
                                }
                                .padding(
                                    start = (16 + (item.level.toInt() - 1) * 14).dp,
                                    end = 16.dp,
                                    top = 12.dp,
                                    bottom = 12.dp,
                                ),
                        )
                    }
                }
            }
        }

        if (showSettings) {
            ModalBottomSheet(onDismissRequest = { showSettings = false }) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 20.dp, vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Text(s.readerSettings, style = MaterialTheme.typography.titleMedium)

                    if (fmt.isScanFormat()) {
                        SettingSwitchRow(s.scrollModeLabel, scanOptions.scrollMode) {
                            scanOptions = scanOptions.copy(scrollMode = it)
                        }
                        SettingSwitchRow(s.autoCropLabel, scanOptions.autoCrop) {
                            scanOptions = scanOptions.copy(autoCrop = it)
                        }
                        SettingSwitchRow(s.nightInversionLabel, scanOptions.nightInversion) {
                            scanOptions = scanOptions.copy(nightInversion = it)
                        }
                        SettingSwitchRow(s.twoPageSpreadLabel, scanOptions.twoPageSpread) {
                            scanOptions = scanOptions.copy(twoPageSpread = it)
                        }
                        SettingSwitchRow(s.tapZonesLabel, scanOptions.tapZones) {
                            scanOptions = scanOptions.copy(tapZones = it)
                        }
                        SettingSwitchRow(s.columnModeLabel, scanOptions.columnMode) {
                            scanOptions = scanOptions.copy(columnMode = it)
                        }
                        Text(
                            s.loupeHint,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    } else {
                        Text(s.themeLabel, style = MaterialTheme.typography.labelLarge)
                        SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
                            ReaderThemeMode.entries.forEachIndexed { idx, mode ->
                                val modeTitle = when (mode) {
                                    ReaderThemeMode.LIGHT -> s.themeLight
                                    ReaderThemeMode.SEPIA -> s.themeSepia
                                    ReaderThemeMode.DARK -> s.themeDark
                                }
                                SegmentedButton(
                                    selected = themeMode == mode,
                                    onClick = { themeMode = mode },
                                    shape = SegmentedButtonDefaults.itemShape(idx, ReaderThemeMode.entries.size),
                                    label = { Text(modeTitle) },
                                )
                            }
                        }

                        Text("${s.fontSizeLabel}: ${fontSizePx}px")
                        Slider(
                            value = fontSizePx.toFloat(),
                            onValueChange = { fontSizePx = it.toInt() },
                            valueRange = 12f..32f,
                        )

                        Text("${s.lineHeightLabel}: ${"%.2f".format(lineHeight)}")
                        Slider(
                            value = lineHeight,
                            onValueChange = { lineHeight = it },
                            valueRange = 1.2f..2.2f,
                        )

                        Text("${s.marginsLabel}: ${marginPx}px")
                        Slider(
                            value = marginPx.toFloat(),
                            onValueChange = { marginPx = it.toInt() },
                            valueRange = 8f..64f,
                        )

                        SettingSwitchRow(s.noWrapLabel, noWrap) {
                            noWrap = it
                        }

                        Text(s.encodingLabel, style = MaterialTheme.typography.labelLarge)
                        val encodings = listOf(
                            null to s.encodingAuto,
                            "utf-8" to "UTF-8",
                            "windows-1251" to "CP1251",
                            "koi8-r" to "KOI8-R",
                            "ibm866" to "CP866",
                            "windows-1252" to "CP1252",
                            "utf-16le" to "UTF-16",
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            encodings.forEach { (code, label) ->
                                FilterChip(
                                    selected = selectedEncoding == code,
                                    onClick = {
                                        selectedEncoding = code
                                        onChangeEncoding(code)
                                    },
                                    label = { Text(label) },
                                )
                            }
                        }
                    }
                    Spacer(Modifier.height(16.dp))
                }
            }
        }
    }
}

@Composable
private fun SettingSwitchRow(title: String, checked: Boolean, onCheckedChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(title, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@Composable
private fun SearchBarRow(
    query: String,
    onQueryChange: (String) -> Unit,
    matchCount: Int,
    activeIdx: Int,
    onPrev: () -> Unit,
    onNext: () -> Unit,
    onClose: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OutlinedTextField(
            value = query,
            onValueChange = onQueryChange,
            singleLine = true,
            placeholder = { Text(LocalAppStrings.current.searchHint) },
            modifier = Modifier.weight(1f),
        )
        Spacer(Modifier.width(8.dp))
        Text(
            if (matchCount > 0) "${activeIdx + 1}/$matchCount" else "0",
            style = MaterialTheme.typography.labelMedium,
        )
        IconButton(onClick = onPrev, enabled = matchCount > 0) {
            Icon(Icons.AutoMirrored.Filled.KeyboardArrowLeft, contentDescription = "Предыдущее")
        }
        IconButton(onClick = onNext, enabled = matchCount > 0) {
            Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = "Следующее")
        }
        IconButton(onClick = onClose) {
            Icon(Icons.Default.Close, contentDescription = "Закрыть поиск")
        }
    }
}
