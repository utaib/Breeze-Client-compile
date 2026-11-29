package net.breezeclient.handoff

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import app.tauri.plugin.JSObject
import java.io.File
import java.util.UUID

/**
 * Copies a file the player chose (file picker) or opened with Breeze (a
 * browser, a file manager, the share sheet) into the app's own
 * cache/incoming/ folder, so the app's Rust can check it before anything
 * reaches Minecraft. Nothing is written anywhere else, and the copy stops at
 * MAX_BYTES (the same cap the Rust checks use).
 */
object PackFiles {
    const val MAX_BYTES: Long = 512L * 1024 * 1024

    /** A file opened with Breeze, waiting for the page to ask for it. */
    @Volatile
    var pending: JSObject? = null

    fun incomingFolder(context: Context): File = File(context.cacheDir, "incoming").apply { mkdirs() }

    private fun displayName(context: Context, uri: Uri): String {
        if (uri.scheme == "content") {
            try {
                context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                    if (c.moveToFirst()) {
                        val i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                        if (i >= 0) c.getString(i)?.let { if (it.isNotBlank()) return it }
                    }
                }
            } catch (e: Exception) {
                // fall through to the path's last part
            }
        }
        return uri.lastPathSegment?.substringAfterLast('/') ?: "pack"
    }

    /** { ok, path, name, size, source } or { ok: false, reason }. */
    fun copy(context: Context, uri: Uri, source: String): JSObject {
        val result = JSObject()
        result.put("source", source)
        val folder = incomingFolder(context)
        // Only the newest file waits here.
        folder.listFiles()?.forEach { it.delete() }
        val target = File(folder, UUID.randomUUID().toString())
        var total = 0L
        try {
            val input = context.contentResolver.openInputStream(uri)
                ?: return result.apply { put("ok", false); put("reason", "read_failed") }
            input.use { ins ->
                target.outputStream().use { out ->
                    val buf = ByteArray(64 * 1024)
                    while (true) {
                        val n = ins.read(buf)
                        if (n < 0) break
                        total += n
                        if (total > MAX_BYTES) {
                            out.close()
                            target.delete()
                            result.put("ok", false)
                            result.put("reason", "too_big")
                            return result
                        }
                        out.write(buf, 0, n)
                    }
                }
            }
        } catch (e: Exception) {
            target.delete()
            result.put("ok", false)
            result.put("reason", "read_failed")
            return result
        }
        result.put("ok", true)
        result.put("path", target.absolutePath)
        result.put("name", displayName(context, uri).take(200))
        result.put("size", total)
        return result
    }
}
