package net.breezeclient.handoff

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle

/**
 * "Open with Breeze" and "Share to Breeze" for .mcpack, .mcaddon, .mcworld
 * and .mctemplate files (a pack downloaded in the browser, from Modrinth,
 * MCPEDL or anywhere). It copies the file into the app's cache for its
 * checks, opens the app, and closes. The app shows what the file is and asks
 * before handing it to Minecraft.
 */
class OpenPackActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val uri = incomingUri(intent)
        if (uri == null) {
            finish()
            return
        }
        val app = applicationContext
        Thread {
            PackFiles.pending = PackFiles.copy(app, uri, if (intent.action == Intent.ACTION_SEND) "share" else "open")
            runOnUiThread {
                packageManager.getLaunchIntentForPackage(packageName)?.let {
                    it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
                    startActivity(it)
                }
                finish()
            }
        }.start()
    }

    private fun incomingUri(intent: Intent?): Uri? {
        intent ?: return null
        return when (intent.action) {
            Intent.ACTION_VIEW -> intent.data
            Intent.ACTION_SEND -> if (Build.VERSION.SDK_INT >= 33) {
                intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
            } else {
                @Suppress("DEPRECATION")
                intent.getParcelableExtra(Intent.EXTRA_STREAM) as? Uri
            }
            else -> null
        }
    }
}
