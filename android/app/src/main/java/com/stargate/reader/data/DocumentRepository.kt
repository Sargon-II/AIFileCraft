package com.stargate.reader.data

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import android.util.Base64
import android.webkit.JavascriptInterface
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.WebViewAssetLoader
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.json.JSONObject
import uniffi.stargate_reader_core.DocFormat
import uniffi.stargate_reader_core.ParsedDocument
import uniffi.stargate_reader_core.parseDocument
import uniffi.stargate_reader_core.parseDocumentWithEncoding
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

data class LoadedDocument(
    val uri: Uri,
    val displayName: String,
    val rawBytes: ByteArray,
    val parsed: ParsedDocument,
)

class DocumentRepository(private val context: Context) {

    fun queryDisplayName(uri: Uri): String {
        if (uri.scheme == "content") {
            context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                ?.use { cursor ->
                    if (cursor.moveToFirst()) {
                        val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                        if (idx >= 0) {
                            val name = cursor.getString(idx)
                            if (!name.isNullOrBlank()) return name
                        }
                    }
                }
        }
        return uri.lastPathSegment?.substringAfterLast('/') ?: "document"
    }

    suspend fun loadDocument(uri: Uri, encodingOverride: String? = null): LoadedDocument = withContext(Dispatchers.IO) {
        val name = queryDisplayName(uri)
        val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
            ?: throw IllegalStateException("Cannot open input stream for $uri")
        val parsed = if (encodingOverride == null) {
            parseDocument(name, bytes)
        } else {
            parseDocumentWithEncoding(name, bytes, encodingOverride)
        }
        LoadedDocument(uri = uri, displayName = name, rawBytes = bytes, parsed = parsed)
    }

    suspend fun reparseBytes(
        uri: Uri,
        displayName: String,
        rawBytes: ByteArray,
        encodingOverride: String?,
    ): LoadedDocument = withContext(Dispatchers.Default) {
        val parsed = parseDocumentWithEncoding(displayName, rawBytes, encodingOverride)
        LoadedDocument(uri = uri, displayName = displayName, rawBytes = rawBytes, parsed = parsed)
    }

    suspend fun saveTextDocument(uri: Uri, text: String) = withContext(Dispatchers.IO) {
        context.contentResolver.openOutputStream(uri, "wt")?.use { out ->
            out.write(text.toByteArray(Charsets.UTF_8))
            out.flush()
        } ?: throw IllegalStateException("Cannot open output stream for $uri")
    }
}

class PdfPageSession(private val pfd: ParcelFileDescriptor) : AutoCloseable {
    private val renderer = PdfRenderer(pfd)
    private val mutex = Mutex()
    val pageCount: Int get() = renderer.pageCount

    suspend fun renderPage(pageIndex: Int, targetWidthPx: Int): Bitmap = mutex.withLock {
        withContext(Dispatchers.IO) {
            val safeIndex = pageIndex.coerceIn(0, (renderer.pageCount - 1).coerceAtLeast(0))
            renderer.openPage(safeIndex).use { page ->
                val aspect = page.height.toFloat() / page.width.coerceAtLeast(1).toFloat()
                val w = targetWidthPx.coerceIn(400, 2600)
                val h = (w * aspect).toInt().coerceIn(400, 3600)
                val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
                val canvas = Canvas(bmp)
                canvas.drawColor(Color.WHITE)
                page.render(bmp, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                bmp
            }
        }
    }

    override fun close() {
        renderer.close()
        pfd.close()
    }
}

/**
 * Offline DjVu rasterizer backed by bundled `assets/web/djvu.js` inside a headless WebView.
 * Outputs standard Bitmaps so DjVu shares the exact same Rust auto-crop, column mode,
 * loupe, and night inversion pipeline as PDF scans.
 */
class DjvuPageSession(context: Context, private val djvuBytes: ByteArray) : AutoCloseable {
    private val mainHandler = Handler(Looper.getMainLooper())
    private val pending = ConcurrentHashMap<Int, CompletableDeferred<Bitmap>>()
    private val reqSeq = AtomicInteger(1)
    private val ready = CompletableDeferred<Int>()
    private var webView: WebView? = null
    var pageCount: Int = 1
        private set

    init {
        mainHandler.post {
            val assetLoader = WebViewAssetLoader.Builder()
                .addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(context))
                .build()
            val wv = WebView(context).apply {
                settings.javaScriptEnabled = true
                settings.blockNetworkLoads = true
                settings.allowFileAccess = false
                addJavascriptInterface(object {
                    @JavascriptInterface
                    fun onPageRendered(requestId: Int, @Suppress("UNUSED_PARAMETER") pageIndex: Int, dataUrl: String) {
                        val b64 = dataUrl.substringAfter("base64,", "")
                        val bytes = Base64.decode(b64, Base64.DEFAULT)
                        val bmp = BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
                        val def = pending.remove(requestId)
                        if (bmp != null) {
                            def?.complete(bmp)
                        } else {
                            def?.completeExceptionally(IllegalStateException("Failed decoding DjVu PNG"))
                        }
                    }

                    @JavascriptInterface
                    fun onError(msg: String) {
                        if (!ready.isCompleted) {
                            ready.completeExceptionally(IllegalStateException(msg))
                        }
                    }
                }, "DjvuBridge")

                webViewClient = object : WebViewClient() {
                    override fun shouldInterceptRequest(
                        view: WebView,
                        request: WebResourceRequest,
                    ): WebResourceResponse? = assetLoader.shouldInterceptRequest(request.url)

                    override fun onPageFinished(view: WebView, url: String) {
                        val b64 = Base64.encodeToString(djvuBytes, Base64.NO_WRAP)
                        val quoted = JSONObject.quote(b64)
                        view.evaluateJavascript("window.loadDjvuBase64($quoted)") { res ->
                            val cnt = res?.toIntOrNull() ?: 1
                            pageCount = cnt.coerceAtLeast(1)
                            if (!ready.isCompleted) ready.complete(pageCount)
                        }
                    }
                }
                loadUrl("https://appassets.androidplatform.net/assets/web/djvu_rasterizer.html")
            }
            webView = wv
        }
    }

    suspend fun renderPage(pageIndex: Int): Bitmap {
        val total = ready.await()
        val safeIdx = pageIndex.coerceIn(0, (total - 1).coerceAtLeast(0))
        val id = reqSeq.getAndIncrement()
        val def = CompletableDeferred<Bitmap>()
        pending[id] = def
        mainHandler.post {
            webView?.evaluateJavascript("window.renderDjvuPage($safeIdx, $id)", null)
        }
        return def.await()
    }

    override fun close() {
        mainHandler.post {
            webView?.destroy()
            webView = null
        }
    }
}

fun bitmapToRgba(bitmap: Bitmap): ByteArray {
    val argb = if (bitmap.config == Bitmap.Config.ARGB_8888) {
        bitmap
    } else {
        bitmap.copy(Bitmap.Config.ARGB_8888, false)
    }
    val buf = ByteBuffer.allocate(argb.byteCount)
    argb.copyPixelsToBuffer(buf)
    return buf.array()
}

fun rgbaToBitmap(rgba: ByteArray, width: Int, height: Int): Bitmap {
    val bmp = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
    bmp.copyPixelsFromBuffer(ByteBuffer.wrap(rgba))
    return bmp
}

fun DocFormat.label(): String = when (this) {
    DocFormat.PDF -> "PDF"
    DocFormat.DJVU -> "DjVu"
    DocFormat.EPUB -> "EPUB"
    DocFormat.MOBI -> "MOBI"
    DocFormat.FB2 -> "FB2"
    DocFormat.MARKDOWN -> "MD"
    DocFormat.JSON -> "JSON"
    DocFormat.LATEX -> "LaTeX"
    DocFormat.MERMAID -> "Mermaid"
    DocFormat.SVG -> "SVG"
    DocFormat.HTML -> "HTML"
    DocFormat.ABC -> "ABC"
    DocFormat.SKILL -> "SKILL"
    DocFormat.TSX -> "TSX"
    DocFormat.PY -> "PY"
    DocFormat.XML -> "XML"
    DocFormat.YAML -> "YAML"
    DocFormat.TXT -> "TXT"
    DocFormat.UNKNOWN -> "FILE"
}

fun DocFormat.isEditable(): Boolean = when (this) {
    DocFormat.MARKDOWN,
    DocFormat.JSON,
    DocFormat.LATEX,
    DocFormat.MERMAID,
    DocFormat.SVG,
    DocFormat.HTML,
    DocFormat.ABC,
    DocFormat.SKILL,
    DocFormat.TSX,
    DocFormat.PY,
    DocFormat.XML,
    DocFormat.YAML,
    DocFormat.TXT -> true
    else -> false
}

fun DocFormat.isScanFormat(): Boolean = this == DocFormat.PDF || this == DocFormat.DJVU
