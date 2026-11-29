package net.breezeclient.handoff

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.core.content.FileProvider
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

@InvokeArg
class ShareArgs {
    var fileName: String = ""
}

/**
 * Hands the Breeze add-on to Minecraft and opens the game.
 *
 * The add-on goes to the game as a content URI from this app's own
 * FileProvider (only <cache>/addon/ is shared), with read permission granted
 * to com.mojang.minecraftpe alone. The game imports it itself; nothing is
 * written into the game's folders.
 */
@TauriPlugin
class HandoffPlugin(private val activity: Activity) : Plugin(activity) {
    companion object {
        const val GAME = "com.mojang.minecraftpe"
        private val ADDON_NAME = Regex("^Breeze-\\d{1,5}\\.\\d{1,5}\\.\\d{1,5}\\.mcaddon$")
    }

    private fun addonFolder(): File = File(activity.cacheDir, "addon").apply { mkdirs() }

    private fun gameInstalled(): Boolean = try {
        if (Build.VERSION.SDK_INT >= 33) {
            activity.packageManager.getPackageInfo(GAME, PackageManager.PackageInfoFlags.of(0))
        } else {
            @Suppress("DEPRECATION")
            activity.packageManager.getPackageInfo(GAME, 0)
        }
        true
    } catch (e: PackageManager.NameNotFoundException) {
        false
    }

    private fun outcome(invoke: Invoke, ok: Boolean, reason: String? = null) {
        val result = JSObject()
        result.put("ok", ok)
        if (reason != null) result.put("reason", reason)
        invoke.resolve(result)
    }

    @Command
    fun gameStatus(invoke: Invoke) {
        val result = JSObject()
        result.put("installed", gameInstalled())
        invoke.resolve(result)
    }

    @Command
    fun addonDir(invoke: Invoke) {
        val result = JSObject()
        result.put("path", addonFolder().absolutePath)
        invoke.resolve(result)
    }

    @Command
    fun shareAddon(invoke: Invoke) {
        val args = invoke.parseArgs(ShareArgs::class.java)
        if (!ADDON_NAME.matches(args.fileName)) return outcome(invoke, false, "bad_name")
        val file = File(addonFolder(), args.fileName)
        if (!file.isFile) return outcome(invoke, false, "missing")
        if (!gameInstalled()) return outcome(invoke, false, "not_installed")

        val uri: Uri = FileProvider.getUriForFile(activity, activity.packageName + ".breeze.handoff", file)
        activity.grantUriPermission(GAME, uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK
        val typed = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/octet-stream")
            setPackage(GAME)
            addFlags(flags)
        }
        // Some game versions match these files by name only, with no type.
        val untyped = Intent(Intent.ACTION_VIEW).apply {
            data = uri
            setPackage(GAME)
            addFlags(flags)
        }
        for (intent in listOf(typed, untyped)) {
            try {
                activity.startActivity(intent)
                return outcome(invoke, true)
            } catch (e: ActivityNotFoundException) {
                // try the next form
            } catch (e: SecurityException) {
                // try the next form
            }
        }
        outcome(invoke, false, "game_refused")
    }

    @Command
    fun openGame(invoke: Invoke) {
        val launch = activity.packageManager.getLaunchIntentForPackage(GAME)
            ?: return outcome(invoke, false, "not_installed")
        launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        try {
            activity.startActivity(launch)
            outcome(invoke, true)
        } catch (e: ActivityNotFoundException) {
            outcome(invoke, false, "not_installed")
        }
    }
}
