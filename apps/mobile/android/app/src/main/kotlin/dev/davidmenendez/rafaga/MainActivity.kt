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
}
