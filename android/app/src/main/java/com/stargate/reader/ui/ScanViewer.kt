package com.stargate.reader.ui

import android.graphics.Bitmap
import android.graphics.Rect
import android.util.LruCache
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.CenterFocusStrong
import androidx.compose.material.icons.filled.MenuBook
import androidx.compose.material.icons.filled.ViewAgenda
import androidx.compose.material.icons.filled.ViewColumn
import androidx.compose.material3.FilterChip
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.layout.ContentScale
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import kotlinx.coroutines.launch
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.stargate.reader.data.bitmapToRgba
import com.stargate.reader.data.rgbaToBitmap
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.stargate_reader_core.ColumnRegion
import uniffi.stargate_reader_core.CropBox
import uniffi.stargate_reader_core.computeAutoCrop
import uniffi.stargate_reader_core.detectColumns
import uniffi.stargate_reader_core.invertRgbaNightMode
import kotlin.math.min
import kotlin.math.roundToInt

data class ScanViewOptions(
    val autoCrop: Boolean = true,
    val nightInversion: Boolean = false,
    val twoPageSpread: Boolean = false,
    val tapZones: Boolean = true,
    val columnMode: Boolean = false,
    val scrollMode: Boolean = true,
)

private data class ProcessedPage(
    val bitmap: Bitmap,
    val cropBox: CropBox,
    val columns: List<ColumnRegion>,
)

@Composable
fun ScanViewer(
    pageIndex: Int,
    pageCount: Int,
    options: ScanViewOptions,
    onOptionsChange: (ScanViewOptions) -> Unit,
    renderPage: suspend (Int) -> Bitmap,
    onPageChange: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val s = LocalAppStrings.current
    var primaryPage by remember { mutableStateOf<ProcessedPage?>(null) }
    var secondaryPage by remember { mutableStateOf<ProcessedPage?>(null) }
    var loading by remember { mutableStateOf(true) }
    var errorMsg by remember { mutableStateOf<String?>(null) }

    var zoom by remember { mutableFloatStateOf(1f) }
    var pan by remember { mutableStateOf(Offset.Zero) }
    var columnIdx by remember { mutableIntStateOf(0) }
    var viewSize by remember { mutableStateOf(IntSize.Zero) }

    // Floating loupe state (long-press drag)
    var loupeActive by remember { mutableStateOf(false) }
    var loupePos by remember { mutableStateOf(Offset.Zero) }

    val scrollCache = remember(pageCount, options.autoCrop, options.nightInversion) {
        LruCache<Int, Bitmap>(6)
    }
    val listState = rememberLazyListState(initialFirstVisibleItemIndex = pageIndex)
    val scope = rememberCoroutineScope()

    LaunchedEffect(pageIndex, options.scrollMode, options.autoCrop, options.nightInversion, options.twoPageSpread, options.columnMode) {
        if (options.scrollMode) {
            loading = false
            return@LaunchedEffect
        }
        loading = true
        errorMsg = null
        columnIdx = 0
        zoom = 1f
        pan = Offset.Zero

        try {
            val raw1 = renderPage(pageIndex)
            val proc1 = processBitmapWithRust(raw1, options)
            primaryPage = proc1

            if (options.twoPageSpread && pageIndex + 1 < pageCount) {
                val raw2 = renderPage(pageIndex + 1)
                secondaryPage = processBitmapWithRust(raw2, options)
            } else {
                secondaryPage = null
            }
        } catch (e: Exception) {
            errorMsg = e.message ?: "Ошибка рендера страницы"
        } finally {
            loading = false
        }
    }

    val bgColor = if (options.nightInversion) Color(0xFF141518) else Color(0xFFE5E7EB)

    Column(modifier = modifier.fillMaxSize().background(bgColor)) {
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .onSizeChanged { viewSize = it }
                // Long press + drag detector for floating loupe
                .pointerInput(primaryPage, zoom, pan) {
                    awaitPointerEventScope {
                        var pressTime = 0L
                        var startPos = Offset.Zero
                        var trackingLoupe = false
                        while (true) {
                            val event = awaitPointerEvent(PointerEventPass.Initial)
                            val changes = event.changes
                            if (changes.size == 1) {
                                val c = changes[0]
                                if (c.pressed && !c.previousPressed) {
                                    pressTime = System.currentTimeMillis()
                                    startPos = c.position
                                    trackingLoupe = false
                                } else if (c.pressed) {
                                    val elapsed = System.currentTimeMillis() - pressTime
                                    val dist = (c.position - startPos).getDistance()
                                    if (!trackingLoupe && elapsed > 380 && dist < 24f) {
                                        trackingLoupe = true
                                        loupeActive = true
                                    }
                                    if (trackingLoupe) {
                                        loupePos = c.position
                                        c.consume()
                                    }
                                } else if (!c.pressed && trackingLoupe) {
                                    trackingLoupe = false
                                    loupeActive = false
                                    c.consume()
                                }
                            } else {
                                trackingLoupe = false
                                loupeActive = false
                            }
                        }
                    }
                }
                // Pinch-zoom and pan (works in both single-page and scroll mode)
                .pointerInput(options.columnMode, options.scrollMode, viewSize) {
                    detectTransformGestures { _, panDelta, zoomDelta, _ ->
                        if (loupeActive) return@detectTransformGestures
                        val newZoom = (zoom * zoomDelta).coerceIn(1f, 5f)
                        zoom = newZoom
                        if (newZoom <= 1.01f) {
                            pan = Offset.Zero
                        } else if (options.scrollMode) {
                            val maxPanX = ((newZoom - 1f) * viewSize.width / 2f).coerceAtLeast(0f)
                            pan = Offset(
                                x = (pan.x + panDelta.x).coerceIn(-maxPanX, maxPanX),
                                y = 0f,
                            )
                        } else {
                            pan += panDelta
                        }
                    }
                }
                // Tap zones for page turn & double-tap zoom/reset
                .pointerInput(pageIndex, pageCount, options.tapZones, options.twoPageSpread) {
                    detectTapGestures(
                        onDoubleTap = {
                            if (zoom > 1.2f) {
                                zoom = 1f
                                pan = Offset.Zero
                            } else {
                                zoom = 2.2f
                            }
                        },
                        onTap = { tapPos ->
                            if (!options.tapZones || zoom > 1.15f || viewSize.width == 0) return@detectTapGestures
                            val step = if (options.twoPageSpread) 2 else 1
                            val relX = tapPos.x / viewSize.width.toFloat()
                            if (relX < 0.22f && pageIndex > 0) {
                                onPageChange((pageIndex - step).coerceAtLeast(0))
                            } else if (relX > 0.78f && pageIndex + 1 < pageCount) {
                                onPageChange((pageIndex + step).coerceAtMost(pageCount - 1))
                            }
                        },
                    )
                },
            contentAlignment = Alignment.Center,
        ) {
            if (options.scrollMode) {
                LaunchedEffect(listState, pageCount) {
                    snapshotFlow { listState.firstVisibleItemIndex }.collect { idx ->
                        if (idx in 0 until pageCount && idx != pageIndex) {
                            onPageChange(idx)
                        }
                    }
                }
                LazyColumn(
                    state = listState,
                    modifier = Modifier
                        .fillMaxSize()
                        .graphicsLayer {
                            scaleX = zoom
                            scaleY = zoom
                            translationX = pan.x
                        },
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(pageCount, key = { it }) { idx ->
                        ScrollableScanPage(
                            pageIndex = idx,
                            options = options,
                            zoom = zoom,
                            cache = scrollCache,
                            renderPage = renderPage,
                        )
                    }
                }
            } else if (loading) {
                CircularProgressIndicator()
            } else if (errorMsg != null) {
                Text(
                    errorMsg ?: "",
                    color = MaterialTheme.colorScheme.error,
                    modifier = Modifier.padding(24.dp),
                )
            } else if (primaryPage != null) {
                val p1 = primaryPage!!
                val p2 = secondaryPage

                Canvas(modifier = Modifier.fillMaxSize()) {
                    val canvasW = size.width
                    val canvasH = size.height

                    val drawCroppedBitmap = { proc: ProcessedPage, dstLeft: Float, dstTop: Float, dstW: Float, dstH: Float, colOverride: ColumnRegion? ->
                        val bmp = proc.bitmap
                        val box = colOverride ?: if (options.autoCrop) {
                            ColumnRegion(proc.cropBox.left, proc.cropBox.top, proc.cropBox.right, proc.cropBox.bottom)
                        } else {
                            ColumnRegion(0f, 0f, 1f, 1f)
                        }

                        val srcX = (box.left * bmp.width).roundToInt().coerceIn(0, bmp.width - 1)
                        val srcY = (box.top * bmp.height).roundToInt().coerceIn(0, bmp.height - 1)
                        val srcR = (box.right * bmp.width).roundToInt().coerceIn(srcX + 1, bmp.width)
                        val srcB = (box.bottom * bmp.height).roundToInt().coerceIn(srcY + 1, bmp.height)

                        val srcW = (srcR - srcX).toFloat()
                        val srcH = (srcB - srcY).toFloat()
                        val fitScale = min(dstW / srcW, dstH / srcH)
                        val drawW = srcW * fitScale * zoom
                        val drawH = srcH * fitScale * zoom

                        val centerX = dstLeft + dstW / 2f + pan.x
                        val centerY = dstTop + dstH / 2f + pan.y
                        val outL = (centerX - drawW / 2f).roundToInt()
                        val outT = (centerY - drawH / 2f).roundToInt()
                        val outR = (centerX + drawW / 2f).roundToInt()
                        val outB = (centerY + drawH / 2f).roundToInt()

                        val img = bmp.asImageBitmap()
                        drawImage(
                            image = img,
                            srcOffset = IntOffset(srcX, srcY),
                            srcSize = IntSize(srcR - srcX, srcB - srcY),
                            dstOffset = IntOffset(outL, outT),
                            dstSize = IntSize((outR - outL).coerceAtLeast(1), (outB - outT).coerceAtLeast(1)),
                        )
                    }

                    if (p2 != null && !options.columnMode) {
                        val halfW = canvasW / 2f - 6f
                        drawCroppedBitmap(p1, 0f, 0f, halfW, canvasH, null)
                        drawCroppedBitmap(p2, halfW + 12f, 0f, halfW, canvasH, null)
                    } else {
                        val activeCol = if (options.columnMode && p1.columns.isNotEmpty()) {
                            p1.columns[columnIdx.coerceIn(0, p1.columns.lastIndex)]
                        } else null
                        drawCroppedBitmap(p1, 0f, 0f, canvasW, canvasH, activeCol)
                    }

                    // Draw crisp circular floating loupe (2.5x zoom) above finger
                    if (loupeActive) {
                        val bmp = p1.bitmap
                        val box = if (options.columnMode && p1.columns.isNotEmpty()) {
                            p1.columns[columnIdx.coerceIn(0, p1.columns.lastIndex)]
                        } else if (options.autoCrop) {
                            ColumnRegion(p1.cropBox.left, p1.cropBox.top, p1.cropBox.right, p1.cropBox.bottom)
                        } else {
                            ColumnRegion(0f, 0f, 1f, 1f)
                        }

                        val srcX = (box.left * bmp.width).roundToInt().coerceIn(0, bmp.width - 1)
                        val srcY = (box.top * bmp.height).roundToInt().coerceIn(0, bmp.height - 1)
                        val srcR = (box.right * bmp.width).roundToInt().coerceIn(srcX + 1, bmp.width)
                        val srcB = (box.bottom * bmp.height).roundToInt().coerceIn(srcY + 1, bmp.height)
                        val srcW = (srcR - srcX).toFloat()
                        val srcH = (srcB - srcY).toFloat()
                        val fitScale = min(canvasW / srcW, canvasH / srcH)
                        val drawW = srcW * fitScale * zoom
                        val drawH = srcH * fitScale * zoom
                        val pageLeft = canvasW / 2f + pan.x - drawW / 2f
                        val pageTop = canvasH / 2f + pan.y - drawH / 2f

                        val normInDrawX = ((loupePos.x - pageLeft) / drawW).coerceIn(0f, 1f)
                        val normInDrawY = ((loupePos.y - pageTop) / drawH).coerceIn(0f, 1f)
                        val bmpCenterX = srcX + normInDrawX * srcW
                        val bmpCenterY = srcY + normInDrawY * srcH

                        val radius = 120f
                        val loupeCenter = Offset(
                            loupePos.x.coerceIn(radius + 12f, canvasW - radius - 12f),
                            (loupePos.y - radius - 70f).coerceAtLeast(radius + 12f),
                        )

                        val sampleHalf = (radius / (fitScale * zoom * 2.4f)).coerceAtLeast(20f)
                        val sRect = Rect(
                            (bmpCenterX - sampleHalf).roundToInt().coerceIn(0, bmp.width - 2),
                            (bmpCenterY - sampleHalf).roundToInt().coerceIn(0, bmp.height - 2),
                            (bmpCenterX + sampleHalf).roundToInt().coerceIn(1, bmp.width),
                            (bmpCenterY + sampleHalf).roundToInt().coerceIn(1, bmp.height),
                        )
                        val dRect = Rect(
                            (loupeCenter.x - radius).roundToInt(),
                            (loupeCenter.y - radius).roundToInt(),
                            (loupeCenter.x + radius).roundToInt(),
                            (loupeCenter.y + radius).roundToInt(),
                        )

                        val clip = Path().apply {
                            addOval(
                                androidx.compose.ui.geometry.Rect(
                                    loupeCenter.x - radius,
                                    loupeCenter.y - radius,
                                    loupeCenter.x + radius,
                                    loupeCenter.y + radius,
                                )
                            )
                        }
                        clipPath(clip) {
                            drawRect(Color.White, topLeft = Offset(loupeCenter.x - radius, loupeCenter.y - radius), size = androidx.compose.ui.geometry.Size(radius * 2, radius * 2))
                            drawIntoCanvas { canvas ->
                                canvas.nativeCanvas.drawBitmap(bmp, sRect, dRect, null)
                            }
                        }
                        drawCircle(
                            color = Color(0xFF2563EB),
                            radius = radius,
                            center = loupeCenter,
                            style = androidx.compose.ui.graphics.drawscope.Stroke(width = 4f),
                        )
                    }
                }
            }

            if (pageCount > 1) {
                val frac = pageIndex.toFloat() / (pageCount - 1).coerceAtLeast(1).toFloat()
                FastEdgeScrollbar(
                    fraction = frac,
                    isScrolling = options.scrollMode && listState.isScrollInProgress,
                    labelProvider = { f ->
                        val p = (f * (pageCount - 1)).roundToInt().coerceIn(0, pageCount - 1) + 1
                        "${s.pageShort} $p / $pageCount"
                    },
                    onScrub = { f ->
                        val target = (f * (pageCount - 1)).roundToInt().coerceIn(0, pageCount - 1)
                        onPageChange(target)
                        if (options.scrollMode) {
                            scope.launch { listState.scrollToItem(target) }
                        }
                    },
                )
            }
        }

        // Bottom navigation bar for pages & column-stepping
        Surface(tonalElevation = 3.dp, modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    val step = if (options.twoPageSpread && !options.columnMode) 2 else 1
                    IconButton(
                        enabled = pageIndex > 0,
                        onClick = { onPageChange((pageIndex - step).coerceAtLeast(0)) },
                    ) {
                        Icon(Icons.AutoMirrored.Filled.KeyboardArrowLeft, contentDescription = "Назад")
                    }
                    Text(
                        text = if (options.twoPageSpread && pageIndex + 1 < pageCount && !options.columnMode) {
                            "${s.pageShort} ${pageIndex + 1}-${pageIndex + 2} / $pageCount"
                        } else {
                            "${s.pageShort} ${pageIndex + 1} / $pageCount"
                        },
                        style = MaterialTheme.typography.labelLarge,
                    )
                    IconButton(
                        enabled = pageIndex + 1 < pageCount,
                        onClick = { onPageChange((pageIndex + step).coerceAtMost(pageCount - 1)) },
                    ) {
                        Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = "Вперёд")
                    }
                }

                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    FilterChip(
                        selected = options.scrollMode,
                        onClick = { onOptionsChange(options.copy(scrollMode = !options.scrollMode)) },
                        leadingIcon = {
                            Icon(
                                if (options.scrollMode) Icons.Default.ViewAgenda else Icons.Default.MenuBook,
                                contentDescription = null,
                            )
                        },
                        label = { Text(if (options.scrollMode) s.scrollChip else s.pagesChip) },
                    )
                    val cols = primaryPage?.columns.orEmpty()
                    if (options.columnMode && cols.size > 1) {
                        Icon(Icons.Default.ViewColumn, contentDescription = null)
                        Spacer(Modifier.width(4.dp))
                        IconButton(
                            enabled = columnIdx > 0,
                            onClick = {
                                columnIdx = (columnIdx - 1).coerceAtLeast(0)
                                zoom = 1f
                                pan = Offset.Zero
                            },
                        ) {
                            Icon(Icons.AutoMirrored.Filled.KeyboardArrowLeft, contentDescription = "Пред. колонка")
                        }
                        Text("${s.colShort} ${columnIdx + 1}/${cols.size}", style = MaterialTheme.typography.labelMedium)
                        IconButton(
                            enabled = columnIdx + 1 < cols.size,
                            onClick = {
                                columnIdx = (columnIdx + 1).coerceAtMost(cols.lastIndex)
                                zoom = 1f
                                pan = Offset.Zero
                            },
                        ) {
                            Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = "След. колонка")
                        }
                    }

                    if (zoom > 1.05f) {
                        FilledTonalIconButton(
                            onClick = {
                                zoom = 1f
                                pan = Offset.Zero
                            },
                        ) {
                            Icon(Icons.Default.CenterFocusStrong, contentDescription = "Сбросить зум")
                        }
                    }
                }
            }
        }
    }
}

private suspend fun processBitmapWithRust(raw: Bitmap, options: ScanViewOptions): ProcessedPage =
    withContext(Dispatchers.Default) {
        val rgba = bitmapToRgba(raw)
        val cropBox = if (options.autoCrop) {
            computeAutoCrop(rgba, raw.width.toUInt(), raw.height.toUInt(), 235u)
        } else {
            CropBox(0f, 0f, 1f, 1f)
        }
        val columns = if (options.columnMode) {
            detectColumns(rgba, raw.width.toUInt(), raw.height.toUInt())
        } else {
            emptyList()
        }
        val finalBmp = if (options.nightInversion) {
            val inv = invertRgbaNightMode(rgba)
            rgbaToBitmap(inv, raw.width, raw.height)
        } else {
            raw
        }
        ProcessedPage(bitmap = finalBmp, cropBox = cropBox, columns = columns)
    }

@Composable
private fun ScrollableScanPage(
    pageIndex: Int,
    options: ScanViewOptions,
    zoom: Float,
    cache: LruCache<Int, Bitmap>,
    renderPage: suspend (Int) -> Bitmap,
) {
    var pageBmp by remember(pageIndex, options.autoCrop, options.nightInversion) {
        mutableStateOf<Bitmap?>(cache.get(pageIndex))
    }
    var pageError by remember(pageIndex) { mutableStateOf<String?>(null) }

    LaunchedEffect(pageIndex, options.autoCrop, options.nightInversion) {
        if (pageBmp != null) return@LaunchedEffect
        try {
            val raw = renderPage(pageIndex)
            val proc = processBitmapWithRust(raw, options.copy(columnMode = false))
            val bmp = proc.bitmap
            val cropped = if (options.autoCrop) {
                val x = (proc.cropBox.left * bmp.width).roundToInt().coerceIn(0, (bmp.width - 1).coerceAtLeast(0))
                val y = (proc.cropBox.top * bmp.height).roundToInt().coerceIn(0, (bmp.height - 1).coerceAtLeast(0))
                val w = ((proc.cropBox.right - proc.cropBox.left) * bmp.width).roundToInt().coerceIn(1, (bmp.width - x).coerceAtLeast(1))
                val h = ((proc.cropBox.bottom - proc.cropBox.top) * bmp.height).roundToInt().coerceIn(1, (bmp.height - y).coerceAtLeast(1))
                if (x == 0 && y == 0 && w == bmp.width && h == bmp.height) {
                    bmp
                } else {
                    Bitmap.createBitmap(bmp, x, y, w, h)
                }
            } else {
                bmp
            }
            cache.put(pageIndex, cropped)
            pageBmp = cropped
            pageError = null
        } catch (t: Throwable) {
            pageError = t.message ?: "Ошибка страницы ${pageIndex + 1}"
        }
    }

    val bmp = pageBmp
    if (pageError != null) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(140.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(pageError ?: "", color = MaterialTheme.colorScheme.error)
        }
    } else if (bmp == null) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(320.dp),
            contentAlignment = Alignment.Center,
        ) {
            CircularProgressIndicator()
        }
    } else {
        val ratio = bmp.width.toFloat() / bmp.height.coerceAtLeast(1).toFloat()
        Image(
            bitmap = bmp.asImageBitmap(),
            contentDescription = "Страница ${pageIndex + 1}",
            contentScale = ContentScale.FillWidth,
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(ratio)
                .padding(horizontal = if (zoom > 1.05f) 0.dp else 4.dp),
        )
    }
}
