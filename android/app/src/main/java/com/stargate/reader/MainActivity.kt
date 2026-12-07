package com.stargate.reader

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.FolderOpen
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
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
import androidx.compose.ui.unit.dp
import com.stargate.reader.data.BookmarkEntry
import com.stargate.reader.data.DocumentRepository
import com.stargate.reader.data.LoadedDocument
import com.stargate.reader.data.ReaderDbHelper
import com.stargate.reader.data.RecentFileEntry
import com.stargate.reader.data.label
import com.stargate.reader.ui.LocalAppStrings
import com.stargate.reader.ui.ReaderScreen
import com.stargate.reader.ui.ShelfScreen
import com.stargate.reader.ui.resolveAppLangCode
import com.stargate.reader.ui.stringsFor
import com.stargate.reader.ui.theme.StargateReaderTheme
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {

    private lateinit var db: ReaderDbHelper
    private lateinit var repo: DocumentRepository
    private val pendingExternalUri = mutableStateOf<Uri?>(null)

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        if (intent.action == Intent.ACTION_VIEW) {
            pendingExternalUri.value = intent.data
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        db = ReaderDbHelper(applicationContext)
        repo = DocumentRepository(applicationContext)

        if (intent?.action == Intent.ACTION_VIEW) {
            pendingExternalUri.value = intent.data
        }

        val prefs = getSharedPreferences("aifilecraft_prefs", Context.MODE_PRIVATE)

        setContent {
            var langPref by remember { mutableStateOf(prefs.getString("app_lang", null)) }
            val resolvedStrings = remember(langPref) { stringsFor(resolveAppLangCode(langPref)) }

            CompositionLocalProvider(LocalAppStrings provides resolvedStrings) {
                StargateReaderTheme {
                    val s = LocalAppStrings.current
                    val scope = rememberCoroutineScope()
                var recentFiles by remember { mutableStateOf<List<RecentFileEntry>>(emptyList()) }
                var bookmarks by remember { mutableStateOf<List<BookmarkEntry>>(emptyList()) }
                var activeDoc by remember { mutableStateOf<LoadedDocument?>(null) }
                var initialPage by remember { mutableIntStateOf(0) }
                var initialScrollY by remember { mutableFloatStateOf(0f) }
                var isLoading by remember { mutableStateOf(false) }
                var loadError by remember { mutableStateOf<String?>(null) }

                fun refreshShelf() {
                    recentFiles = db.listRecent()
                    bookmarks = db.listBookmarks()
                }

                fun openDocumentUri(uri: Uri, targetPage: Int? = null) {
                    scope.launch {
                        isLoading = true
                        loadError = null
                        runCatching {
                            val loaded = repo.loadDocument(uri)
                            val prev = db.getRecent(uri.toString())
                            initialPage = targetPage ?: prev?.lastPage ?: 0
                            initialScrollY = if (targetPage != null) 0f else (prev?.scrollY ?: 0f)
                            db.upsertRecent(
                                uri = uri.toString(),
                                displayName = loaded.displayName,
                                format = loaded.parsed.format.label(),
                                lastPage = initialPage,
                                scrollY = initialScrollY,
                                totalPages = loaded.parsed.pageCount.toInt(),
                            )
                            refreshShelf()
                            loaded
                        }.onSuccess {
                            activeDoc = it
                        }.onFailure { err ->
                            loadError = err.message ?: "Не удалось открыть файл"
                        }
                        isLoading = false
                    }
                }

                val extUri = pendingExternalUri.value
                LaunchedEffect(extUri) {
                    refreshShelf()
                    if (extUri != null) {
                        pendingExternalUri.value = null
                        openDocumentUri(extUri)
                    }
                }

                val openPickerLauncher = rememberLauncherForActivityResult(
                    contract = ActivityResultContracts.OpenDocument(),
                ) { uri ->
                    if (uri != null) {
                        runCatching {
                            contentResolver.takePersistableUriPermission(
                                uri,
                                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                            )
                        }.onFailure {
                            runCatching {
                                contentResolver.takePersistableUriPermission(
                                    uri,
                                    Intent.FLAG_GRANT_READ_URI_PERMISSION,
                                )
                            }
                        }
                        openDocumentUri(uri)
                    }
                }

                when {
                    isLoading -> {
                        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                CircularProgressIndicator()
                                Spacer(Modifier.height(12.dp))
                                Text(s.openingDocument)
                            }
                        }
                    }

                    loadError != null -> {
                        @OptIn(ExperimentalMaterial3Api::class)
                        Scaffold(
                            topBar = {
                                TopAppBar(
                                    navigationIcon = {
                                        IconButton(onClick = { loadError = null }) {
                                            Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = s.back)
                                        }
                                    },
                                    title = { Text(s.openErrorTitle) },
                                )
                            },
                        ) { errPadding ->
                            Box(
                                Modifier.fillMaxSize().padding(errPadding).padding(24.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                    Text(
                                        loadError ?: "",
                                        color = MaterialTheme.colorScheme.error,
                                    )
                                    Spacer(Modifier.height(16.dp))
                                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                        Button(onClick = { loadError = null }) {
                                            Text(s.backToShelf)
                                        }
                                        OutlinedButton(onClick = {
                                            loadError = null
                                            openPickerLauncher.launch(arrayOf("*/*"))
                                        }) {
                                            Icon(Icons.Default.FolderOpen, contentDescription = null)
                                            Spacer(Modifier.width(6.dp))
                                            Text(s.anotherFile)
                                        }
                                    }
                                }
                            }
                        }
                    }

                    activeDoc != null -> {
                        val doc = activeDoc!!
                        ReaderScreen(
                            document = doc,
                            initialPage = initialPage,
                            initialScrollY = initialScrollY,
                            onBack = {
                                activeDoc = null
                                refreshShelf()
                            },
                            onProgressChanged = { page, scrollY, total ->
                                db.updateProgress(doc.uri.toString(), page, scrollY, total)
                            },
                            onAddBookmark = { pageOrSec, label ->
                                db.addBookmark(doc.uri.toString(), pageOrSec, label)
                                refreshShelf()
                            },
                            onSaveEditable = { newText ->
                                repo.saveTextDocument(doc.uri, newText)
                            },
                            onChangeEncoding = { enc ->
                                scope.launch {
                                    runCatching {
                                        repo.reparseBytes(doc.uri, doc.displayName, doc.rawBytes, enc)
                                    }.onSuccess { updated ->
                                        activeDoc = updated
                                    }
                                }
                            },
                        )
                    }

                    else -> {
                        ShelfScreen(
                            recentFiles = recentFiles,
                            bookmarks = bookmarks,
                            selectedLangCode = langPref,
                            onSelectLangCode = { code ->
                                langPref = code
                                prefs.edit().apply {
                                    if (code == null) remove("app_lang") else putString("app_lang", code)
                                }.apply()
                            },
                            onOpenPicker = { openPickerLauncher.launch(arrayOf("*/*")) },
                            onOpenRecent = { entry ->
                                openDocumentUri(Uri.parse(entry.uri))
                            },
                            onDeleteRecent = { entry ->
                                db.removeRecent(entry.uri)
                                refreshShelf()
                            },
                            onOpenBookmark = { bm ->
                                openDocumentUri(Uri.parse(bm.uri), targetPage = bm.pageOrSection)
                            },
                            onDeleteBookmark = { bm ->
                                db.deleteBookmark(bm.id)
                                refreshShelf()
                            },
                        )
                    }
                }
            }
            }
        }
    }

    override fun onDestroy() {
        db.close()
        super.onDestroy()
    }
}
