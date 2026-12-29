package dev.davidmenendez.rafaga

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

class MainActivity : FlutterActivity() {
    /** Text shared to the app before Dart asked for it ("initial"). */
    private var pendingShare: String? = null
    private var share: MethodChannel? = null

    /** A save or open of a backup file waiting for the document picker. */
    private var pendingFile: MethodChannel.Result? = null
    private var pendingText: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        // Before Flutter: Dart uses the engine started here.
        Engine.ensureStarted(applicationContext)
        super.onCreate(savedInstanceState)
        // Not again when Android recreates the activity (rotation, theme).
        if (savedInstanceState == null) pendingShare = sharedText(intent)
    }

    /** Shared again while the app is open (singleTop): straight to Dart. */
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        sharedText(intent)?.let { share?.invokeMethod("shared", it) }
    }

    private fun sharedText(intent: Intent?): String? =
        if (intent?.action == Intent.ACTION_SEND && intent.type == "text/plain") {
            intent.getStringExtra(Intent.EXTRA_TEXT)?.takeIf { it.isNotBlank() }
        } else {
            null
        }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        share = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "rafaga/share")
            .apply {
                setMethodCallHandler { call, result ->
                    when (call.method) {
                        // Dart asks once its first screen is up.
                        "initial" -> {
                            result.success(pendingShare)
                            pendingShare = null
                        }
                        else -> result.notImplemented()
                    }
                }
            }
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "rafaga/files")
            .setMethodCallHandler { call, result ->
                if (pendingFile != null) {
                    result.error("busy", "a file picker is already open", null)
                    return@setMethodCallHandler
                }
                // The document picker: no storage permission, the user picks
                // the place (Downloads, Drive, a USB stick...).
                val intent = when (call.method) {
                    "save" -> {
                        pendingText = call.argument<String>("text")
                        Intent(Intent.ACTION_CREATE_DOCUMENT)
                            .addCategory(Intent.CATEGORY_OPENABLE)
                            .setType("application/json")
                            .putExtra(Intent.EXTRA_TITLE, call.argument<String>("name"))
                    }
                    // Any type: some file managers do not label .json files.
                    "open" -> Intent(Intent.ACTION_OPEN_DOCUMENT)
                        .addCategory(Intent.CATEGORY_OPENABLE)
                        .setType("*/*")
                    else -> {
                        result.notImplemented()
                        return@setMethodCallHandler
                    }
                }
                pendingFile = result
                try {
                    @Suppress("DEPRECATION")
                    startActivityForResult(
                        intent,
                        if (call.method == "save") SAVE_FILE else OPEN_FILE,
                    )
                } catch (e: ActivityNotFoundException) {
                    pendingFile = null
                    pendingText = null
                    result.error("no_picker", e.message, null)
                }
            }
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "rafaga/update")
            .setMethodCallHandler { call, result ->
                when (call.method) {
                    "install" -> {
                        val path = call.argument<String>("path")
                        val sha256 = call.argument<String>("sha256")
                        if (path == null) {
                            result.error("args", "no path", null)
                            return@setMethodCallHandler
                        }
                        // Hashing a large APK: off the main thread.
                        Thread {
                            val answer = try {
                                Updates.check(this, path, sha256)
                            } catch (e: Exception) {
                                // Unreadable file: not a usable update.
                                "mismatch"
                            }
                            runOnUiThread {
                                try {
                                    result.success(answer ?: Updates.install(this, path))
                                } catch (e: Exception) {
                                    result.error("install", e.message, null)
                                }
                            }
                        }.start()
                    }
                    else -> result.notImplemented()
                }
            }
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "rafaga/background")
            .setMethodCallHandler { call, result ->
                when (call.method) {
                    // Dart calls this when a download starts (the app is visible).
                    "ensure" -> {
                        askForNotifications()
                        Background.ensure(this)
                        result.success(null)
                    }
                    "conditions" -> result.success(mapOf(
                        "supported" to Background.conditionsSupported,
                        "wifiOnly" to Background.wifiOnly(this),
                        "chargingOnly" to Background.chargingOnly(this),
                    ))
                    // Battery guide: is the app exempt from battery
                    // optimisation, and which brand is the phone.
                    "battery" -> result.success(mapOf(
                        "exempt" to getSystemService(PowerManager::class.java)
                            .isIgnoringBatteryOptimizations(packageName),
                        "manufacturer" to Build.MANUFACTURER.lowercase(),
                    ))
                    // The system list of apps under battery optimisation (no
                    // special permission, unlike asking for an exemption).
                    "openBatterySettings" -> result.success(open(
                        Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)))
                    // App info: battery, autostart on Xiaomi and others.
                    "openAppSettings" -> result.success(open(
                        Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                            Uri.fromParts("package", packageName, null))))
                    "setConditions" -> {
                        Background.setConditions(
                            this,
                            call.argument<Boolean>("wifiOnly") == true,
                            call.argument<Boolean>("chargingOnly") == true,
                        )
                        result.success(null)
                    }
                    else -> result.notImplemented()
                }
            }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != SAVE_FILE && requestCode != OPEN_FILE) return
        val result = pendingFile ?: return
        val text = pendingText
        pendingFile = null
        pendingText = null
        val uri = data?.data
        if (resultCode != RESULT_OK || uri == null) {
            result.success(null) // cancelled
            return
        }
        try {
            if (requestCode == SAVE_FILE) {
                contentResolver.openOutputStream(uri, "wt")!!.use {
                    it.write((text ?: "").toByteArray())
                }
                result.success(true)
            } else {
                val bytes = contentResolver.openInputStream(uri)!!.use {
                    // A backup is a few KB; refuse anything huge.
                    it.readNBytesCompat(MAX_BACKUP + 1)
                }
                if (bytes.size > MAX_BACKUP) {
                    result.error("too_big", "not a backup", null)
                } else {
                    result.success(String(bytes, Charsets.UTF_8))
                }
            }
        } catch (e: Exception) {
            result.error("io", e.message, null)
        }
    }

    private fun java.io.InputStream.readNBytesCompat(limit: Int): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        val buf = ByteArray(8192)
        while (out.size() < limit) {
            val n = read(buf, 0, minOf(buf.size, limit - out.size()))
            if (n < 0) break
            out.write(buf, 0, n)
        }
        return out.toByteArray()
    }

    private fun open(intent: Intent): Boolean = try {
        startActivity(intent)
        true
    } catch (e: ActivityNotFoundException) {
        false
    }

    /** Android 13+: progress and completion notifications need the user's OK. */
    private fun askForNotifications() {
        if (Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
        }
    }

    private companion object {
        const val SAVE_FILE = 41
        const val OPEN_FILE = 42
        const val MAX_BACKUP = 4 * 1024 * 1024
    }
}
