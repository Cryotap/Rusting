package dev.rusting.app

import android.annotation.SuppressLint
import android.app.Activity
import android.os.Bundle
import android.os.Process
import android.system.Os
import android.view.Gravity
import android.view.MotionEvent
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.TextView
import java.io.File
import java.io.FileOutputStream

/**
 * The game's screen, in a process of its own so that Java ending or crashing
 * leaves the launcher standing. See crates/phone.
 */
class GameActivity : Activity(), SurfaceHolder.Callback {
    private var started = false

    private external fun show(surface: Surface)
    private external fun touch(x: Int, y: Int, down: Boolean)
    private external fun run()

    @SuppressLint("ClickableViewAccessibility")
    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        val screen = SurfaceView(this)
        screen.holder.addCallback(this)
        screen.setOnTouchListener { _, event ->
            val down = event.actionMasked != MotionEvent.ACTION_UP && event.actionMasked != MotionEvent.ACTION_CANCEL
            if (started) touch(event.x.toInt(), event.y.toInt(), down)
            true
        }
        val note = TextView(this).apply {
            text = "A triangle should spin. Touch the screen, then press Back."
            setTextColor(0xffffffff.toInt())
            textSize = 16f
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(0, 48, 0, 0)
        }
        setContentView(FrameLayout(this).apply {
            addView(screen)
            addView(note)
        })
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        if (started) return
        started = true
        // whatever Java says goes here, for the launcher to show if it fails
        val log = FileOutputStream(File(filesDir, LOG))
        Os.dup2(log.fd, 1)
        Os.dup2(log.fd, 2)
        // Java reads its jars from files, not from inside the app
        val jars = File(cacheDir, "game").apply { mkdirs() }
        val classpath = assets.list("game").orEmpty().joinToString(":") { name ->
            val jar = File(jars, name)
            assets.open("game/$name").use { from -> jar.outputStream().use { from.copyTo(it) } }
            jar.path
        }
        // where the renderer keeps its settings and shader cache
        Os.setenv("MG_DIR_PATH", File(filesDir, "renderer").apply { mkdirs() }.path, true)
        System.loadLibrary("c++_shared")
        System.loadLibrary("rusting_phone")
        Os.setenv("RUSTING_GAME_HOME", intent.getStringExtra(HOME) ?: "", true)
        Os.setenv("RUSTING_GAME_JAR", classpath, true)
        Os.setenv("RUSTING_GAME_LIBRARY", "${applicationInfo.nativeLibraryDir}/librusting_phone.so", true)
        Os.setenv("TMPDIR", cacheDir.path, true)
        show(holder.surface)
        Thread(null, ::run, "java", 8L shl 20).start()
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {}

    // Java cannot be stopped and started again in one process, so the process goes
    override fun surfaceDestroyed(holder: SurfaceHolder) {
        finish()
        Process.killProcess(Process.myPid())
    }

    override fun onWindowFocusChanged(focused: Boolean) {
        super.onWindowFocusChanged(focused)
        @Suppress("DEPRECATION")
        if (focused) {
            window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_FULLSCREEN or
                View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
        }
    }

    companion object {
        const val HOME = "home"
        const val LOG = "game.log"
    }
}
