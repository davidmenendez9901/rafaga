package dev.davidmenendez.rafaga

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.core.content.FileProvider
import java.io.File
import java.security.MessageDigest

/**
 * Installs an update the GitHub build downloaded (Dart: update_source.dart).
 * Android shows its own install prompt and refuses an APK signed with a key
 * other than the installed app's; these checks only fail earlier and with a
 * clearer message. The Play build has no install permission and never
 * offers updates.
 */
object Updates {
    /** Null if [path] is a good update; otherwise the reason, for Dart. */
    fun check(activity: Activity, path: String, sha256: String?): String? {
        val dir = File(activity.cacheDir, "updates").canonicalFile
        val file = File(path).canonicalFile
        if (file.parentFile != dir || !file.isFile) return "wrongApp"
        if (sha256 != null && !sha256.equals(digest(file), ignoreCase = true)) {
            return "mismatch"
        }
        @Suppress("DEPRECATION")
        val info = activity.packageManager.getPackageArchiveInfo(file.path, 0)
        if (info?.packageName != activity.packageName) return "wrongApp"
        return null
    }

    /** Opens Android's install prompt, or the permission screen first. */
    fun install(activity: Activity, path: String): String {
        if (!activity.packageManager.canRequestPackageInstalls()) {
            open(
                activity,
                Intent(
                    Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:${activity.packageName}"),
                ),
            )
            return "needsPermission"
        }
        val uri = FileProvider.getUriForFile(
            activity,
            "${activity.packageName}.files",
            File(path),
        )
        val intent = Intent(Intent.ACTION_VIEW)
            .setDataAndType(uri, "application/vnd.android.package-archive")
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        return if (open(activity, intent)) "started" else "wrongApp"
    }

    private fun open(activity: Activity, intent: Intent): Boolean = try {
        activity.startActivity(intent)
        true
    } catch (e: ActivityNotFoundException) {
        false
    }

    private fun digest(file: File): String {
        val md = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buf = ByteArray(1 shl 16)
            while (true) {
                val n = input.read(buf)
                if (n < 0) break
                md.update(buf, 0, n)
            }
        }
        return md.digest().joinToString("") { "%02x".format(it) }
    }
}
