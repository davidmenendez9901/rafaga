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

    private fun mime(name: String) = MimeTypeMap.getSingleton()
        .getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase())
        ?: "application/octet-stream"

    /** Opens (creating, never truncating) a file; returns a detached fd or -1. */
    @JvmStatic
    fun open(path: String): Int = try {
        val file = File(path)
        val pfd = if (inMediaStore(file)) {
            val uri = find(file) ?: app.contentResolver.insert(
                MediaStore.Downloads.EXTERNAL_CONTENT_URI,
                ContentValues().apply {
                    put(MediaStore.MediaColumns.DISPLAY_NAME, file.name)
                    put(MediaStore.MediaColumns.RELATIVE_PATH, relativePath(file))
                    put(MediaStore.MediaColumns.MIME_TYPE, mime(file.name))
                },
            ) ?: return -1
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
        if (inMediaStore(file)) find(file) != null else file.exists()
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
