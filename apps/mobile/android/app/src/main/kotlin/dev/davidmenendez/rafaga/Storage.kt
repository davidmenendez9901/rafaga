package dev.davidmenendez.rafaga

import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.ParcelFileDescriptor
import android.os.StatFs
import android.provider.MediaStore
import android.util.Log
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import java.io.File

/**
 * Download files for the Rust engine (called from `rust/src/android.rs`).
 *
 * Android 10+: new downloads go to the shared Downloads folder
 * (`Download/Ráfaga`) through MediaStore, which needs no permission for
 * the app's own files. The engine still names files by path; paths under
 * [publicDir] map to MediaStore entries, anything else is a plain file
 * (the app's own folder, used on Android 8–9 and by older downloads).
 */
object Storage {
    private lateinit var app: Context

    fun init(context: Context) {
        app = context.applicationContext
    }

    /** `/storage/emulated/0/Download/Ráfaga`. */
    val publicDir: File
        get() = File(
            Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS),
            "Ráfaga",
        )

    /** Where new downloads go. */
    fun downloadDir(context: Context): File = if (Build.VERSION.SDK_INT >= 29) {
        publicDir
    } else {
        File(context.getExternalFilesDir(null) ?: context.filesDir, "Downloads")
    }

    private fun inMediaStore(file: File) = Build.VERSION.SDK_INT >= 29 &&
        file.canonicalPath.startsWith(publicDir.canonicalPath + File.separator)

    /** `Download/Ráfaga/<subfolders>/` for MediaStore's RELATIVE_PATH. */
    private fun relativePath(file: File): String {
        val downloads = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
        val sub = file.parentFile!!.canonicalPath.removePrefix(downloads.canonicalPath)
        return Environment.DIRECTORY_DOWNLOADS + sub + "/"
    }

    private fun find(file: File): Uri? {
        val collection = MediaStore.Downloads.EXTERNAL_CONTENT_URI
        app.contentResolver.query(
            collection,
            arrayOf(MediaStore.MediaColumns._ID),
            "${MediaStore.MediaColumns.RELATIVE_PATH} = ? AND ${MediaStore.MediaColumns.DISPLAY_NAME} = ?",
            arrayOf(relativePath(file), file.name),
            null,
        )?.use { c ->
            if (c.moveToFirst()) return ContentUris.withAppendedId(collection, c.getLong(0))
        }
        return null
    }

    /** Creates an entry; MediaStore renames it if the name is taken. */
    private fun insert(file: File): Uri? = app.contentResolver.insert(
        MediaStore.Downloads.EXTERNAL_CONTENT_URI,
        ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, file.name)
            put(MediaStore.MediaColumns.RELATIVE_PATH, relativePath(file))
            put(MediaStore.MediaColumns.MIME_TYPE, mime(file.name))
        },
    )

    private fun nameOf(uri: Uri): String? = app.contentResolver.query(
        uri, arrayOf(MediaStore.MediaColumns.DISPLAY_NAME), null, null, null,
    )?.use { c -> if (c.moveToFirst()) c.getString(0) else null }

    /**
     * Whether a file the app cannot see (left by an uninstalled copy of the
     * app, another flavor, or copied in) already has this name: a test
     * entry, deleted right away, would be renamed. The app only sees its own
     * entries. Not a pending entry: those live under a temporary name, so
     * MediaStore does not rename them.
     */
    private fun nameTaken(file: File): Boolean {
        val uri = insert(file) ?: return true
        return try {
            nameOf(uri) != file.name
        } finally {
            app.contentResolver.delete(uri, null, null)
        }
    }

    private fun mime(name: String) = MimeTypeMap.getSingleton()
        .getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase())
        ?: "application/octet-stream"

    /** Opens (creating, never truncating) a file; returns a detached fd or -1. */
    @JvmStatic
    fun open(path: String): Int = try {
        val file = File(path)
        val pfd = if (inMediaStore(file)) {
            val uri = find(file) ?: insert(file)?.also { uri ->
                // Renamed: the engine would write one file and later reopen
                // another. Fail instead; the user can retry.
                if (nameOf(uri) != file.name) {
                    app.contentResolver.delete(uri, null, null)
                    Log.e("Rafaga", "name taken in Downloads: ${file.name}")
                    return -1
                }
            } ?: return -1
            // "rw" keeps what is there (resume); "w" could truncate.
            app.contentResolver.openFileDescriptor(uri, "rw")
        } else {
            file.parentFile?.mkdirs()
            ParcelFileDescriptor.open(
                file,
                ParcelFileDescriptor.MODE_READ_WRITE or ParcelFileDescriptor.MODE_CREATE,
            )
        }
        pfd?.detachFd() ?: -1
    } catch (e: Exception) {
        Log.e("Rafaga", "open failed: $path", e)
        -1
    }

    @JvmStatic
    fun exists(path: String): Boolean = try {
        val file = File(path)
        if (inMediaStore(file)) find(file) != null || nameTaken(file) else file.exists()
    } catch (e: Exception) {
        false
    }

    @JvmStatic
    fun remove(path: String): Boolean = try {
        val file = File(path)
        if (inMediaStore(file)) {
            find(file)?.let { app.contentResolver.delete(it, null, null) }
            true
        } else {
            !file.exists() || file.delete()
        }
    } catch (e: Exception) {
        Log.e("Rafaga", "remove failed: $path", e)
        false
    }

    @JvmStatic
    fun availableSpace(dir: String): Long = try {
        val target = if (inMediaStore(File(dir, "x"))) {
            Environment.getExternalStorageDirectory()
        } else {
            generateSequence(File(dir)) { it.parentFile }.first { it.exists() }
        }
        StatFs(target.path).availableBytes
    } catch (e: Exception) {
        0
    }

    /** A content URI another app can open, for the Open action. */
    fun uriFor(context: Context, path: String): Uri? {
        val file = File(path)
        return if (inMediaStore(file)) {
            find(file)
        } else if (file.exists()) {
            try {
                FileProvider.getUriForFile(context, "${context.packageName}.files", file)
            } catch (e: IllegalArgumentException) {
                null
            }
        } else {
            null
        }
    }

    fun mimeOf(path: String) = mime(File(path).name)
}
