package com.stargate.reader.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AutoFixHigh
import androidx.compose.material.icons.filled.Save
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import uniffi.stargate_reader_core.DocFormat
import uniffi.stargate_reader_core.formatJsonSource
import uniffi.stargate_reader_core.renderEditablePreview

@Composable
fun SourceEditorPanel(
    format: DocFormat,
    source: String,
    onSourceChange: (String) -> Unit,
    onSave: (String) -> Unit,
    isTablet: Boolean,
    theme: ReaderThemeMode,
    fontSizePx: Int,
    lineHeight: Float,
    marginPx: Int,
    modifier: Modifier = Modifier,
) {
    val s = LocalAppStrings.current
    var previewHtml by remember { mutableStateOf("") }
    var syntaxError by remember { mutableStateOf<String?>(null) }
    var phoneTab by remember { mutableIntStateOf(0) } // 0 = Editor, 1 = Preview

    LaunchedEffect(format, source) {
        delay(220)
        try {
            previewHtml = renderEditablePreview(format, source)
            syntaxError = null
        } catch (e: Exception) {
            syntaxError = e.message ?: s.syntaxErrorDefault
        }
    }

    Column(modifier = modifier.fillMaxSize()) {
        // Editor toolbar
        Surface(tonalElevation = 2.dp, modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (!isTablet) {
                    SingleChoiceSegmentedButtonRow {
                        SegmentedButton(
                            selected = phoneTab == 0,
                            onClick = { phoneTab = 0 },
                            shape = SegmentedButtonDefaults.itemShape(index = 0, count = 2),
                            label = { Text(s.codeTab) },
                        )
                        SegmentedButton(
                            selected = phoneTab == 1,
                            onClick = { phoneTab = 1 },
                            shape = SegmentedButtonDefaults.itemShape(index = 1, count = 2),
                            label = { Text(s.previewTab) },
                        )
                    }
                } else {
                    Text(
                        s.splitLabel,
                        style = MaterialTheme.typography.labelLarge,
                    )
                }

                Spacer(Modifier.weight(1f))

                if (format == DocFormat.JSON) {
                    OutlinedButton(
                        onClick = {
                            try {
                                val pretty = formatJsonSource(source, true)
                                onSourceChange(pretty)
                                syntaxError = null
                            } catch (e: Exception) {
                                syntaxError = e.message
                            }
                        },
                    ) {
                        Icon(Icons.Default.AutoFixHigh, contentDescription = null)
                        Spacer(Modifier.width(4.dp))
                        Text("Pretty")
                    }
                }

                Button(onClick = { onSave(source) }) {
                    Icon(Icons.Default.Save, contentDescription = null)
                    Spacer(Modifier.width(4.dp))
                    Text(s.save)
                }
            }
        }

        if (syntaxError != null) {
            Surface(
                color = MaterialTheme.colorScheme.errorContainer,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    text = syntaxError ?: "",
                    color = MaterialTheme.colorScheme.onErrorContainer,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                )
            }
        }

        if (isTablet) {
            Row(modifier = Modifier.fillMaxSize()) {
                EditorBox(
                    source = source,
                    onSourceChange = onSourceChange,
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight(),
                )
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight(),
                ) {
                    ReflowWebViewer(
                        htmlBody = previewHtml,
                        theme = theme,
                        fontSizePx = fontSizePx,
                        lineHeight = lineHeight,
                        marginPx = marginPx,
                        searchQuery = "",
                        activeMatchIndex = 0,
                        anchorToScroll = null,
                        initialScrollY = 0f,
                        onSearchCountChanged = {},
                        onScrollChanged = {},
                        modifier = Modifier.fillMaxSize(),
                    )
                }
            }
        } else {
            if (phoneTab == 0) {
                EditorBox(
                    source = source,
                    onSourceChange = onSourceChange,
                    modifier = Modifier.fillMaxSize(),
                )
            } else {
                ReflowWebViewer(
                    htmlBody = previewHtml,
                    theme = theme,
                    fontSizePx = fontSizePx,
                    lineHeight = lineHeight,
                    marginPx = marginPx,
                    searchQuery = "",
                    activeMatchIndex = 0,
                    anchorToScroll = null,
                    initialScrollY = 0f,
                    onSearchCountChanged = {},
                    onScrollChanged = {},
                    modifier = Modifier.fillMaxSize(),
                )
            }
        }
    }
}

@Composable
private fun EditorBox(
    source: String,
    onSourceChange: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    OutlinedTextField(
        value = source,
        onValueChange = onSourceChange,
        modifier = modifier.padding(8.dp),
        textStyle = TextStyle(
            fontFamily = FontFamily.Monospace,
            fontSize = 14.sp,
            lineHeight = 20.sp,
        ),
        placeholder = { Text(LocalAppStrings.current.editorPlaceholder) },
    )
}
