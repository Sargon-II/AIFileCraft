package com.stargate.reader.data

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper

data class RecentFileEntry(
    val uri: String,
    val displayName: String,
    val format: String,
    val lastOpened: Long,
    val lastPage: Int,
    val scrollY: Float,
    val totalPages: Int,
)

data class BookmarkEntry(
    val id: Long,
    val uri: String,
    val pageOrSection: Int,
    val label: String,
    val createdAt: Long,
)

class ReaderDbHelper(context: Context) :
    SQLiteOpenHelper(context, "stargate_reader.db", null, 1) {

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE recent_files (
                uri TEXT PRIMARY KEY,
                display_name TEXT NOT NULL,
                format TEXT NOT NULL,
                last_opened INTEGER NOT NULL,
                last_page INTEGER NOT NULL DEFAULT 0,
                scroll_y REAL NOT NULL DEFAULT 0,
                total_pages INTEGER NOT NULL DEFAULT 1
            )
            """.trimIndent()
        )
        db.execSQL(
            """
            CREATE TABLE bookmarks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                uri TEXT NOT NULL,
                page_or_section INTEGER NOT NULL,
                label TEXT NOT NULL,
                created_at INTEGER NOT NULL
            )
            """.trimIndent()
        )
        db.execSQL("CREATE INDEX idx_bookmarks_uri ON bookmarks(uri)")
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) = Unit

    fun upsertRecent(
        uri: String,
        displayName: String,
        format: String,
        lastPage: Int,
        scrollY: Float,
        totalPages: Int,
    ) {
        val values = ContentValues().apply {
            put("uri", uri)
            put("display_name", displayName)
            put("format", format)
            put("last_opened", System.currentTimeMillis())
            put("last_page", lastPage)
            put("scroll_y", scrollY)
            put("total_pages", totalPages.coerceAtLeast(1))
        }
        writableDatabase.insertWithOnConflict(
            "recent_files",
            null,
            values,
            SQLiteDatabase.CONFLICT_REPLACE,
        )
    }

    fun updateProgress(uri: String, lastPage: Int, scrollY: Float, totalPages: Int) {
        val values = ContentValues().apply {
            put("last_opened", System.currentTimeMillis())
            put("last_page", lastPage)
            put("scroll_y", scrollY)
            put("total_pages", totalPages.coerceAtLeast(1))
        }
        writableDatabase.update("recent_files", values, "uri = ?", arrayOf(uri))
    }

    fun getRecent(uri: String): RecentFileEntry? {
        readableDatabase.rawQuery(
            "SELECT uri, display_name, format, last_opened, last_page, scroll_y, total_pages FROM recent_files WHERE uri = ?",
            arrayOf(uri),
        ).use { c ->
            if (!c.moveToFirst()) return null
            return RecentFileEntry(
                uri = c.getString(0),
                displayName = c.getString(1),
                format = c.getString(2),
                lastOpened = c.getLong(3),
                lastPage = c.getInt(4),
                scrollY = c.getFloat(5),
                totalPages = c.getInt(6),
            )
        }
    }

    fun listRecent(limit: Int = 40): List<RecentFileEntry> {
        val out = mutableListOf<RecentFileEntry>()
        readableDatabase.rawQuery(
            "SELECT uri, display_name, format, last_opened, last_page, scroll_y, total_pages FROM recent_files ORDER BY last_opened DESC LIMIT ?",
            arrayOf(limit.toString()),
        ).use { c ->
            while (c.moveToNext()) {
                out.add(
                    RecentFileEntry(
                        uri = c.getString(0),
                        displayName = c.getString(1),
                        format = c.getString(2),
                        lastOpened = c.getLong(3),
                        lastPage = c.getInt(4),
                        scrollY = c.getFloat(5),
                        totalPages = c.getInt(6),
                    )
                )
            }
        }
        return out
    }

    fun removeRecent(uri: String) {
        writableDatabase.delete("recent_files", "uri = ?", arrayOf(uri))
        writableDatabase.delete("bookmarks", "uri = ?", arrayOf(uri))
    }

    fun addBookmark(uri: String, pageOrSection: Int, label: String): Long {
        val values = ContentValues().apply {
            put("uri", uri)
            put("page_or_section", pageOrSection)
            put("label", label)
            put("created_at", System.currentTimeMillis())
        }
        return writableDatabase.insert("bookmarks", null, values)
    }

    fun listBookmarks(uri: String? = null): List<BookmarkEntry> {
        val out = mutableListOf<BookmarkEntry>()
        val query = if (uri == null) {
            readableDatabase.rawQuery(
                "SELECT id, uri, page_or_section, label, created_at FROM bookmarks ORDER BY created_at DESC LIMIT 100",
                null,
            )
        } else {
            readableDatabase.rawQuery(
                "SELECT id, uri, page_or_section, label, created_at FROM bookmarks WHERE uri = ? ORDER BY page_or_section ASC, created_at DESC",
                arrayOf(uri),
            )
        }
        query.use { c ->
            while (c.moveToNext()) {
                out.add(
                    BookmarkEntry(
                        id = c.getLong(0),
                        uri = c.getString(1),
                        pageOrSection = c.getInt(2),
                        label = c.getString(3),
                        createdAt = c.getLong(4),
                    )
                )
            }
        }
        return out
    }

    fun deleteBookmark(id: Long) {
        writableDatabase.delete("bookmarks", "id = ?", arrayOf(id.toString()))
    }
}
