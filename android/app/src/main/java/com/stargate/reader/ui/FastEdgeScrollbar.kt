package com.stargate.reader.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlin.math.roundToInt

/**
 * Right-edge fast scrollbar that appears automatically when the user touches the right edge
 * or scrolls, and lets them scrub smoothly through the document.
 */
@Composable
fun FastEdgeScrollbar(
    fraction: Float,
    isScrolling: Boolean = false,
    labelProvider: ((Float) -> String)? = null,
    onScrub: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    var visible by remember { mutableStateOf(false) }
    var dragging by remember { mutableStateOf(false) }
    var dragFraction by remember { mutableFloatStateOf(fraction.coerceIn(0f, 1f)) }

    LaunchedEffect(isScrolling, fraction) {
        if (isScrolling) {
            visible = true
        }
    }

    LaunchedEffect(visible, dragging, fraction) {
        if (visible && !dragging) {
            delay(1400)
            visible = false
        }
    }

    val activeFraction = if (dragging) dragFraction else fraction.coerceIn(0f, 1f)

    BoxWithConstraints(
        modifier = modifier.fillMaxSize(),
        contentAlignment = Alignment.TopEnd,
    ) {
        val density = LocalDensity.current
        val trackHeightPx = with(density) { (maxHeight - 24.dp).toPx().coerceAtLeast(1f) }
        val thumbHeightDp = 48.dp
        val thumbHeightPx = with(density) { thumbHeightDp.toPx() }
        val usablePx = (trackHeightPx - thumbHeightPx).coerceAtLeast(1f)

        // Invisible touch strip on the right edge (28dp wide) that wakes up & scrubs the scrollbar
        Box(
            modifier = Modifier
                .fillMaxHeight()
                .width(28.dp)
                .pointerInput(usablePx) {
                    detectTapGestures(
                        onPress = { offset ->
                            visible = true
                            val f = ((offset.y - thumbHeightPx / 2f) / usablePx).coerceIn(0f, 1f)
                            dragFraction = f
                            onScrub(f)
                        },
                    )
                }
                .pointerInput(usablePx) {
                    detectDragGestures(
                        onDragStart = { offset ->
                            visible = true
                            dragging = true
                            val f = ((offset.y - thumbHeightPx / 2f) / usablePx).coerceIn(0f, 1f)
                            dragFraction = f
                            onScrub(f)
                        },
                        onDragEnd = { dragging = false },
                        onDragCancel = { dragging = false },
                        onDrag = { change, _ ->
                            change.consume()
                            val f = ((change.position.y - thumbHeightPx / 2f) / usablePx).coerceIn(0f, 1f)
                            dragFraction = f
                            onScrub(f)
                        },
                    )
                },
        )

        AnimatedVisibility(
            visible = visible || dragging,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier
                .align(Alignment.TopEnd)
                .padding(top = 12.dp, end = 4.dp),
        ) {
            val yOffset = (activeFraction * usablePx).roundToInt()
            Box(modifier = Modifier.offset { IntOffset(0, yOffset) }) {
                if (dragging && labelProvider != null) {
                    Surface(
                        color = MaterialTheme.colorScheme.inverseSurface,
                        shape = RoundedCornerShape(12.dp),
                        modifier = Modifier
                            .align(Alignment.CenterEnd)
                            .padding(end = 14.dp),
                    ) {
                        Text(
                            text = labelProvider(activeFraction),
                            color = MaterialTheme.colorScheme.inverseOnSurface,
                            style = MaterialTheme.typography.labelSmall,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                        )
                    }
                }
                Box(
                    modifier = Modifier
                        .align(Alignment.CenterEnd)
                        .width(if (dragging) 8.dp else 6.dp)
                        .height(thumbHeightDp)
                        .background(
                            color = MaterialTheme.colorScheme.primary.copy(alpha = if (dragging) 0.9f else 0.6f),
                            shape = RoundedCornerShape(4.dp),
                        ),
                )
            }
        }
    }
}
