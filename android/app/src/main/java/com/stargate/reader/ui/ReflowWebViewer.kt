package com.stargate.reader.ui

import android.annotation.SuppressLint
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.webkit.WebViewAssetLoader
import org.json.JSONObject

enum class ReaderThemeMode(val jsName: String, val title: String) {
    LIGHT("light", "Светлая"),
    SEPIA("sepia", "Сепия"),
    DARK("dark", "Тёмная"),
}

@SuppressLint("SetJavaScriptEnabled")
@Composable
fun ReflowWebViewer(
    htmlBody: String,
    theme: ReaderThemeMode,
    fontSizePx: Int,
    lineHeight: Float,
    marginPx: Int,
    searchQuery: String,
    activeMatchIndex: Int,
    anchorToScroll: String?,
    initialScrollY: Float,
    svgBgMode: String = "light",
    noWrap: Boolean = false,
    onSearchCountChanged: (Int) -> Unit,
    onScrollChanged: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    var pageReady by remember { mutableStateOf(false) }
    var webViewRef by remember { mutableStateOf<WebView?>(null) }
    var scrollFraction by remember { mutableStateOf(0f) }
    var isScrolling by remember { mutableStateOf(false) }

    Box(modifier = modifier.fillMaxSize()) {
        val assetLoader = remember(context) {
            WebViewAssetLoader.Builder()
                .addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(context))
                .build()
        }

        AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                WebView(ctx).apply {
                    settings.javaScriptEnabled = true
                    settings.blockNetworkLoads = true
                    settings.allowFileAccess = false
                    settings.allowContentAccess = false
                    settings.builtInZoomControls = true
                    settings.displayZoomControls = false
                    settings.useWideViewPort = true
                    settings.loadWithOverviewMode = true

                    setOnScrollChangeListener { _, _, scrollY, _, _ ->
                        onScrollChanged(scrollY.toFloat())
                        isScrolling = true
                        this.evaluateJavascript("window.getScrollFraction ? window.getScrollFraction() : 0") { res ->
                            scrollFraction = res?.toFloatOrNull()?.coerceIn(0f, 1f) ?: 0f
                            isScrolling = false
                        }
                    }

                    webViewClient = object : WebViewClient() {
                        override fun shouldInterceptRequest(
                            view: WebView,
                            request: WebResourceRequest,
                        ): WebResourceResponse? = assetLoader.shouldInterceptRequest(request.url)

                        override fun onPageFinished(view: WebView, url: String) {
                            pageReady = true
                        }
                    }
                    loadUrl("https://appassets.androidplatform.net/assets/web/reader.html")
                    webViewRef = this
                }
            },
            update = { wv ->
                webViewRef = wv
            },
        )

        FastEdgeScrollbar(
            fraction = scrollFraction,
            isScrolling = isScrolling,
            labelProvider = { f -> "${(f * 100).toInt()}%" },
            onScrub = { f ->
                scrollFraction = f
                webViewRef?.evaluateJavascript("window.scrollToFraction && window.scrollToFraction($f);", null)
            },
        )
    }

    DisposableEffect(Unit) {
        onDispose {
            webViewRef?.destroy()
            webViewRef = null
        }
    }

    // Inject new HTML content when ready or when htmlBody changes
    LaunchedEffect(pageReady, htmlBody) {
        val wv = webViewRef ?: return@LaunchedEffect
        if (!pageReady) return@LaunchedEffect
        val qHtml = JSONObject.quote(htmlBody)
        val qTheme = JSONObject.quote(theme.jsName)
        wv.evaluateJavascript(
            "window.setDocumentContent($qHtml, $qTheme, $fontSizePx, $lineHeight, $marginPx, $noWrap); window.setSvgBgMode(${JSONObject.quote(svgBgMode)});",
        ) {
            if (initialScrollY > 0f) {
                wv.postDelayed({ wv.scrollTo(0, initialScrollY.toInt()) }, 120)
            }
        }
    }

    // Update typography/theme immediately without full DOM reset
    LaunchedEffect(pageReady, theme, fontSizePx, lineHeight, marginPx, svgBgMode, noWrap) {
        val wv = webViewRef ?: return@LaunchedEffect
        if (!pageReady) return@LaunchedEffect
        val qTheme = JSONObject.quote(theme.jsName)
        wv.evaluateJavascript(
            "window.updateTypography($qTheme, $fontSizePx, $lineHeight, $marginPx, $noWrap); window.setSvgBgMode(${JSONObject.quote(svgBgMode)});",
            null,
        )
    }

    // Highlight search query
    LaunchedEffect(pageReady, htmlBody, searchQuery) {
        val wv = webViewRef ?: return@LaunchedEffect
        if (!pageReady) return@LaunchedEffect
        val qQuery = JSONObject.quote(searchQuery)
        wv.evaluateJavascript("window.highlightQuery($qQuery);") { res ->
            val count = res?.toIntOrNull() ?: 0
            onSearchCountChanged(count)
        }
    }

    // Jump between matches
    LaunchedEffect(pageReady, activeMatchIndex) {
        val wv = webViewRef ?: return@LaunchedEffect
        if (!pageReady || searchQuery.isBlank()) return@LaunchedEffect
        wv.evaluateJavascript("window.scrollToMatch($activeMatchIndex);", null)
    }

    // Jump to TOC anchor
    LaunchedEffect(pageReady, anchorToScroll) {
        val wv = webViewRef ?: return@LaunchedEffect
        val anc = anchorToScroll ?: return@LaunchedEffect
        if (!pageReady) return@LaunchedEffect
        wv.evaluateJavascript("window.scrollToAnchor(${JSONObject.quote(anc)});", null)
    }
}
