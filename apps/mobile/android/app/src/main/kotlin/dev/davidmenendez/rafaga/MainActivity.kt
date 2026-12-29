package dev.davidmenendez.rafaga

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

class MainActivity : FlutterActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        // Before Flutter: Dart uses the engine started here.
        Engine.ensureStarted(applicationContext)
        super.onCreate(savedInstanceState)
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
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
