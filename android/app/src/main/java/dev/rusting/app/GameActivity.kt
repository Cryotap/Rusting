package dev.rusting.app

import android.annotation.SuppressLint
import android.app.Activity
import android.os.Bundle
import android.os.Handler
import android.os.Looper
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
    private lateinit var note: TextView
    private lateinit var controls: View
    private val ticks = Handler(Looper.getMainLooper())

    private external fun show(surface: Surface)
    private external fun touch(x: Int, y: Int, down: Boolean)
    private external fun key(key: Int, down: Boolean)
    private external fun scroll(notches: Int)
    private external fun state(): Int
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
        note = TextView(this).apply {
            text = "Starting Minecraft. The first time takes a few minutes."
            setTextColor(0xffffffff.toInt())
            textSize = 16f
            gravity = Gravity.CENTER
        }
        controls = controls()
        setContentView(FrameLayout(this).apply {
            addView(screen)
            addView(note)
            addView(controls)
        })
    }

    /** The buttons for a world: walking on the left, the rest on the right. */
    private fun controls(): View {
        val unit = (56 * resources.displayMetrics.density).toInt()
        val layer = FrameLayout(this)

        fun button(label: String, side: Int, across: Int, up: Int, press: (Boolean) -> Unit) {
            val view = TextView(this).apply {
                text = label
                textSize = 18f
                gravity = Gravity.CENTER
                setTextColor(0xffffffff.toInt())
                setBackgroundColor(0x55000000)
            }
            view.setOnTouchListener { _, event ->
                when (event.actionMasked) {
                    MotionEvent.ACTION_DOWN -> press(true)
                    MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> press(false)
                }
                true
            }
            layer.addView(view, FrameLayout.LayoutParams(unit - 6, unit - 6, Gravity.BOTTOM or side).apply {
                val edge = unit / 3 + across * unit
                if (side == Gravity.START) leftMargin = edge else rightMargin = edge
                bottomMargin = unit / 3 + up * unit
            })
        }

        // GLFW's numbers for W, A, S, D, E, space and left shift
        button("▲", Gravity.START, 1, 2) { key(87, it) }
        button("◀", Gravity.START, 0, 1) { key(65, it) }
        button("▼", Gravity.START, 1, 0) { key(83, it) }
        button("▶", Gravity.START, 2, 1) { key(68, it) }
        button("Jump", Gravity.END, 0, 1) { key(32, it) }
        button("Sneak", Gravity.END, 1, 0) { key(340, it) }
        button("Bag", Gravity.END, 0, 2) { key(69, it) }
        button("Item", Gravity.END, 1, 2) { if (it) scroll(-1) }
        layer.visibility = View.GONE
        return layer
    }

    // the buttons belong to a world; menus are tapped directly
    private val watch = object : Runnable {
        override fun run() {
            val now = state()
            if (now and 1 != 0) note.visibility = View.GONE
            controls.visibility = if (now and 2 != 0) View.VISIBLE else View.GONE
            ticks.postDelayed(this, 250)
        }
    }

    // Back is Escape, which opens the game's menu and closes its screens
    @Deprecated("the simplest way to catch Back on every Android version we support")
    override fun onBackPressed() {
        if (!started) return
        key(256, true)
        key(256, false)
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        if (started) return
        started = true
        // whatever Java says goes here, for the launcher to show if it fails
        val log = FileOutputStream(File(filesDir, LOG))
        Os.dup2(log.fd, 1)
        Os.dup2(log.fd, 2)
        // where the renderer keeps its settings and shader cache
        Os.setenv("MG_DIR_PATH", File(filesDir, "renderer").apply { mkdirs() }.path, true)
        System.loadLibrary("c++_shared")
        System.loadLibrary("rusting_phone")
        Os.setenv("RUSTING_GAME_HOME", intent.getStringExtra(HOME) ?: "", true)
        Os.setenv("RUSTING_GAME_LAUNCH", File(filesDir, "game.launch").path, true)
        Os.setenv("RUSTING_GAME_LIBRARY", "${applicationInfo.nativeLibraryDir}/librusting_phone.so", true)
        Os.setenv("TMPDIR", cacheDir.path, true)
        show(holder.surface)
        Thread(null, ::run, "java", 8L shl 20).start()
        watch.run()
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
