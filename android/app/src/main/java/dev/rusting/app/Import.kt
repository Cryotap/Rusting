package dev.rusting.app

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import android.widget.Toast
import java.io.File
import java.util.zip.ZipInputStream

/**
 * Copies files the player picks into a version's folders, each to where the
 * game looks for its kind. Another app's file is read only once it is picked.
 */
class Import(private val activity: Activity) {
    private var folder: File? = null

    fun pick(into: String) {
        folder = File(into)
        val wanted = Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType("*/*")
            .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        runCatching { activity.startActivityForResult(wanted, REQUEST) }
    }

    fun picked(request: Int, result: Intent?) {
        val into = folder
        if (request != REQUEST || result == null || into == null) return
        val many = result.clipData
        val chosen = if (many != null) (0 until many.itemCount).map { many.getItemAt(it).uri } else listOfNotNull(result.data)
        // a big pack takes a while, and the screen should stay awake for it
        Thread {
            val added = chosen.count { runCatching { add(it, into) }.getOrDefault(false) }
            val words = if (added == chosen.size) "Added $added file(s)"
            else "Added $added of ${chosen.size}. Rusting takes .litematic, .schem, .jar and .zip files."
            activity.runOnUiThread { Toast.makeText(activity, words, Toast.LENGTH_LONG).show() }
        }.start()
    }

    private fun add(from: Uri, into: File): Boolean {
        val named = activity.contentResolver.query(from, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { if (it.moveToFirst()) it.getString(0) else null } ?: return false
        // the other app chooses the name, so nothing but a plain file name is kept
        val name = named.substringAfterLast('/').substringAfterLast('\\').trimStart('.')
        val kind = when (name.substringAfterLast('.', "").lowercase()) {
            "litematic", "schem" -> "schematics"
            "jar" -> "mods"
            "zip" -> if (shaders(from)) "shaderpacks" else "resourcepacks"
            else -> return false
        }
        val target = File(into, kind).apply { mkdirs() }
        // copied beside and then renamed, so the game never meets half a file
        val part = File(target, "$name.part")
        activity.contentResolver.openInputStream(from)?.use { input ->
            part.outputStream().use { input.copyTo(it) }
        } ?: return false
        return part.renameTo(File(target, name))
    }

    private fun shaders(pack: Uri): Boolean = activity.contentResolver.openInputStream(pack)?.use { input ->
        val zip = ZipInputStream(input)
        generateSequence { zip.nextEntry }.any { it.name.startsWith("shaders/") }
    } ?: false

    private companion object {
        const val REQUEST = 41
    }
}
