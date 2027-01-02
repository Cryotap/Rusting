package dev.rusting.app

import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.view.WindowManager
import android.widget.FrameLayout
import java.io.File

/** Starts the Rust launcher and shows the same screen it shows on a computer. */
class MainActivity : Activity() {
    private lateinit var root: FrameLayout
    private lateinit var page: WebView
    private var signIn: WebView? = null
    private var launcher: Process? = null
    private val fetcher = Fetcher()
    private val files = Import(this)

    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        root = FrameLayout(this)
        page = webView()
        page.webViewClient = object : WebViewClient() {
            // the launcher's own page stays here; links go to the real browser
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                if (request.url.host == "127.0.0.1") return false
                browse(request.url)
                return true
            }
        }
        root.addView(page)
        setContentView(root)
        // a long download should not be cut off by the screen switching off
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        fetcher.start()
        startLauncher()
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun webView() = WebView(this).apply {
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        settings.allowFileAccess = false
        settings.allowContentAccess = false
        layoutParams = FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
    }

    private fun startLauncher() {
        val program = File(applicationInfo.nativeLibraryDir, "librusting_launcher.so")
        val builder = ProcessBuilder(program.path).directory(filesDir).redirectErrorStream(true)
        builder.environment().apply {
            put("HOME", filesDir.path)
            put("TMPDIR", cacheDir.path)
            put("RUSTING_HTTP", fetcher.address)
            put("RUSTING_HTTP_KEY", fetcher.key)
        }
        val process = try {
            builder.start()
        } catch (e: Exception) {
            page.loadData("Rusting could not start on this phone.", "text/plain", "utf-8")
            return
        }
        launcher = process
        Thread {
            process.inputStream.bufferedReader().forEachLine { line ->
                val url = line.substringAfter(' ', "")
                when (line.substringBefore(' ')) {
                    "SHOW" -> runOnUiThread { page.loadUrl(url) }
                    "SIGNIN" -> runOnUiThread { showSignIn(url) }
                    "BROWSE" -> runOnUiThread { browse(Uri.parse(url)) }
                    "GAME" -> runOnUiThread { openGame(url) }
                    "IMPORT" -> runOnUiThread { files.pick(url) }
                    // the launcher has already checked this file against the release
                    "INSTALL" -> runCatching { Installer.install(this, File(url)) }
                }
            }
            // the close button ends the launcher, so the app goes with it
            runOnUiThread { if (!isDestroyed) finishAndRemoveTask() }
        }.start()
    }

    override fun onActivityResult(request: Int, result: Int, data: Intent?) {
        super.onActivityResult(request, result, data)
        files.picked(request, data)
    }

    /** Microsoft's own page over the launcher; nothing of ours can see what is typed. */
    private fun showSignIn(url: String) {
        closeSignIn()
        CookieManager.getInstance().removeAllCookies(null)
        val window = webView()
        window.webViewClient = object : WebViewClient() {
            override fun onPageFinished(view: WebView, loaded: String) {
                // Microsoft has sent us back to the launcher, which now has what it needs
                if (Uri.parse(loaded).host == "localhost") view.postDelayed({ closeSignIn() }, 1200)
            }
        }
        signIn = window
        root.addView(window)
        window.loadUrl(url)
    }

    private fun closeSignIn() {
        signIn?.let {
            root.removeView(it)
            it.destroy()
        }
        signIn = null
    }

    private var playing = false

    private fun openGame(java: String) {
        playing = true
        File(filesDir, GameActivity.LOG).delete()
        startActivity(Intent(this, GameActivity::class.java).putExtra(GameActivity.HOME, java))
    }

    // back from the game: if it never drew anything, show what it had to say
    override fun onResume() {
        super.onResume()
        if (!playing) return
        playing = false
        val log = File(filesDir, GameActivity.LOG)
        val said = if (log.isFile) log.readText() else ""
        // Minecraft says this on the way out of a normal quit
        if ("Stopping!" in said) return
        AlertDialog.Builder(this)
            .setTitle("Minecraft stopped")
            .setMessage(said.takeLast(2500).ifBlank { "It closed without saying why." })
            .setPositiveButton(android.R.string.ok, null)
            .show()
    }

    private fun browse(url: Uri) {
        if (url.scheme == "https") runCatching { startActivity(Intent(Intent.ACTION_VIEW, url)) }
    }

    @Deprecated("the simplest way to catch Back on every Android version we support")
    override fun onBackPressed() {
        if (signIn != null) closeSignIn() else moveTaskToBack(true)
    }

    override fun onWindowFocusChanged(focused: Boolean) {
        super.onWindowFocusChanged(focused)
        @Suppress("DEPRECATION")
        if (focused) {
            window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_FULLSCREEN or
                View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
        }
    }

    override fun onDestroy() {
        launcher?.destroy()
        fetcher.stop()
        super.onDestroy()
    }
}
