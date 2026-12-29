package dev.davidmenendez.rafaga

import android.os.Bundle
import io.flutter.embedding.android.FlutterActivity

class MainActivity : FlutterActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        // Before Flutter starts the engine: its first HTTPS request needs it.
        RafagaNative.initTls(applicationContext)
        super.onCreate(savedInstanceState)
    }
}
