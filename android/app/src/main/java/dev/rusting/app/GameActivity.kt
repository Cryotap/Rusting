package dev.rusting.app

import android.annotation.SuppressLint
import android.app.Activity
import android.os.Build
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.system.Os
import android.view.Gravity
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.EditText
import android.view.inputmethod.InputMethodManager
import android.view.inputmethod.EditorInfo
import android.text.TextWatcher
import android.text.InputType
import android.text.Editable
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
    private lateinit var typing: EditText
    private lateinit var escape: View
    private lateinit var keyboard: View
    private lateinit var chat: View
    private lateinit var menu: View
    private val ticks = Handler(Looper.getMainLooper())
    private var ownMenu = false

    private external fun show(surface: Surface, stretch: Float)
    private external fun touch(x: Int, y: Int, down: Boolean)
    private external fun key(key: Int, down: Boolean)
    private external fun typed(code: Int)
    private external fun state(): Int
    private external fun pad(buttons: Int, lx: Float, ly: Float, rx: Float, ry: Float, lt: Float, rt: Float)
    private external fun run()

    @SuppressLint("ClickableViewAccessibility")
    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        val screen = SurfaceView(this)
        screen.holder.addCallback(this)
        screen.addOnLayoutChangeListener { view, _, _, _, _, _, _, _, _ -> resolution(view.width, view.height, screen) }
        note = TextView(this).apply {
            text = "Starting Minecraft. The first time takes a few minutes."
            setTextColor(0xffffffff.toInt())
            textSize = 16f
            gravity = Gravity.CENTER
        }
        val pad = pad()
        typing = typingBar()
        setContentView(FrameLayout(this).apply {
            addView(screen)
            addView(note)
            addView(pad)
            addView(topButtons())
            addView(typing, FrameLayout.LayoutParams(unit() * 7, unit(), Gravity.TOP or Gravity.CENTER_HORIZONTAL).apply {
                topMargin = unit()
            })
        })
    }

    /**
     * Draws fewer pixels than a dense screen has, which is most of the work a
     * phone's graphics does. The interface scale drops by one step to match, so
     * everything stays the size it was.
     */
    private fun resolution(width: Int, height: Int, screen: SurfaceView) {
        if (width <= height || height == 0) return
        val full = guiScale(width, height)
        var step = full
        while (step > 2 && height * step / full > 900) step--
        stretch = full.toFloat() / step
        screen.holder.setFixedSize(width * step / full, height * step / full)
    }

    /** The game's own automatic interface scale for a window of this size. */
    private fun guiScale(width: Int, height: Int): Int {
        var scale = 1
        while (width / (scale + 1) >= 320 && height / (scale + 1) >= 240) scale++
        return scale
    }

    private fun unit() = (56 * resources.displayMetrics.density).toInt()

    private fun label(words: String, size: Float) = TextView(this).apply {
        text = words
        textSize = size
        gravity = Gravity.CENTER
        setTextColor(0xffffffff.toInt())
        setBackgroundColor(0x77000000)
    }

    private fun tap(code: Int) {
        key(code, true)
        key(code, false)
    }

    /** Along the top: the game's menu, and what only sometimes makes sense. */
    private fun topButtons(): View {
        val row = LinearLayout(this)
        fun button(words: String, press: () -> Unit): View {
            val view = label(words, 14f)
            view.setOnClickListener { press() }
            row.addView(view, LinearLayout.LayoutParams(unit() * 3 / 2, unit() * 2 / 3).apply { marginEnd = 8 })
            view.visibility = View.GONE
            return view
        }
        escape = button("Esc") {
            closeKeyboard()
            tap(256)
        }
        // T opens chat, and right shift the Rusting menu
        chat = button("Chat") {
            tap(84)
            openKeyboard()
        }
        menu = button("Rusting") { tap(344) }
        keyboard = button("Keyboard") { if (typing.visibility == View.VISIBLE) closeKeyboard() else openKeyboard() }
        return FrameLayout(this).apply {
            addView(row, FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.TOP or Gravity.CENTER_HORIZONTAL,
            ).apply { topMargin = 8 })
        }
    }

    /**
     * Where the phone's keyboard types. It shows what has been typed, as the
     * keyboard covers the game's own text box, and passes each change on.
     */
    private fun typingBar(): EditText {
        // spaces in front, so that there is always something to delete
        val padding = "        "
        var resetting = false
        val bar = EditText(this).apply {
            setSingleLine()
            setTextColor(0xffffffff.toInt())
            setBackgroundColor(0xcc000000.toInt())
            // no suggestions, so that letters arrive as they are pressed
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD or
                InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_EXTRACT_UI or
                EditorInfo.IME_FLAG_NO_FULLSCREEN
            visibility = View.GONE
        }
        fun reset() {
            resetting = true
            bar.setText(padding)
            bar.setSelection(padding.length)
            resetting = false
        }
        reset()
        bar.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(text: CharSequence, start: Int, count: Int, after: Int) {}

            override fun onTextChanged(text: CharSequence, start: Int, before: Int, count: Int) {
                if (resetting || !started) return
                repeat(before) { tap(259) }
                text.subSequence(start, start + count).codePoints().forEach { typed(it) }
            }

            override fun afterTextChanged(text: Editable) {
                if (!resetting && text.length < padding.length / 2) bar.post { reset() }
            }
        })
        bar.setOnEditorActionListener { _, _, _ ->
            tap(257)
            closeKeyboard()
            true
        }
        bar.tag = Runnable { reset() }
        return bar
    }

    private fun openKeyboard() {
        (typing.tag as Runnable).run()
        typing.visibility = View.VISIBLE
        typing.requestFocus()
        typing.post { getSystemService(InputMethodManager::class.java).showSoftInput(typing, 0) }
    }

    private fun closeKeyboard() {
        getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(typing.windowToken, 0)
        typing.visibility = View.GONE
    }

    /** One of the round buttons drawn over a world, and the key it holds. */
    private class Press(val view: View, val code: Int)

    /** What one finger is doing, decided by where it came down. */
    private sealed class Finger {
        object Look : Finger()
        class Walk(var x: Float, var y: Float) : Finger()
        class Button(val code: Int) : Finger()
    }

    private val buttons = ArrayList<Press>()
    private val fingers = HashMap<Int, Finger>()
    private var held = emptySet<Int>()
    private lateinit var stick: View
    private lateinit var knob: View
    private var guiScale = 0
    private val controller = Controller()
    /** How many screen pixels each pixel the game draws is stretched over. */
    private var stretch = 1f

    /**
     * The whole screen as one touch area. Android gives a finger to the view it
     * lands on for good, so separate buttons could not be used while another
     * finger looks around.
     */
    @SuppressLint("ClickableViewAccessibility")
    private fun pad(): View {
        val pad = FrameLayout(this)
        pad.addView(controls())
        pad.setOnTouchListener { _, event ->
            if (started) handle(event)
            true
        }
        return pad
    }

    private fun handle(event: MotionEvent) {
        val index = event.actionIndex
        val id = event.getPointerId(index)
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> down(id, event.getX(index), event.getY(index))
            MotionEvent.ACTION_MOVE -> for (i in 0 until event.pointerCount) {
                when (val finger = fingers[event.getPointerId(i)]) {
                    is Finger.Look -> look(event.getX(i), event.getY(i), true)
                    is Finger.Walk -> {
                        finger.x = event.getX(i)
                        finger.y = event.getY(i)
                    }
                    else -> {}
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP, MotionEvent.ACTION_CANCEL -> {
                if (fingers.remove(id) is Finger.Look) {
                    look(event.getX(index), event.getY(index), false)
                }
                if (event.actionMasked != MotionEvent.ACTION_POINTER_UP) fingers.clear()
            }
        }
        press()
    }

    /** Passes a finger on in the game's own pixels. */
    private fun look(x: Float, y: Float, down: Boolean) {
        touch((x / stretch).toInt(), (y / stretch).toInt(), down)
    }

    private fun down(id: Int, x: Float, y: Float) {
        if (controls.visibility == View.VISIBLE) {
            val slot = hotbarSlot(x, y)
            if (slot >= 0) {
                // the number keys, 1 to 9
                tap(49 + slot)
                return
            }
            val button = buttons.firstOrNull {
                x >= it.view.left && x < it.view.right && y >= it.view.top && y < it.view.bottom
            }
            if (button != null) {
                fingers[id] = Finger.Button(button.code)
                return
            }
            // a little beyond the joystick's edge still counts
            val reach = stick.width * 0.65f
            if (kotlin.math.hypot(x - centreX(), y - centreY()) < reach && fingers.values.none { it is Finger.Walk }) {
                fingers[id] = Finger.Walk(x, y)
                return
            }
        }
        if (fingers.values.none { it is Finger.Look }) {
            fingers[id] = Finger.Look
            look(x, y, true)
        }
    }

    /** Which of the nine hotbar slots is under the finger, or -1. */
    private fun hotbarSlot(x: Float, y: Float): Int {
        val width = (controls.width / stretch).toInt()
        val height = (controls.height / stretch).toInt()
        // the automatic scale, until the mod says which is in use
        val scale = if (guiScale == 0) guiScale(width, height) else guiScale
        // the hotbar is 182 by 22, centred at the bottom, with slots 20 apart
        val across = x / stretch - (width - 182 * scale) / 2f
        if (y / stretch < height - 22 * scale || across < 0 || across >= 182 * scale) return -1
        return ((across / scale - 1) / 20).toInt().coerceIn(0, 8)
    }

    private fun centreX() = (stick.left + stick.right) / 2f

    private fun centreY() = (stick.top + stick.bottom) / 2f

    /** Which way the joystick is pushed: one key, or two on a diagonal. */
    private fun walking(finger: Finger.Walk): List<Int> {
        val across = finger.x - centreX()
        val along = finger.y - centreY()
        val far = kotlin.math.hypot(across, along)
        if (far < stick.width * 0.12f) return emptyList()
        // sin 22.5 degrees, which makes all eight ways as wide as each other
        val part = far * 0.383f
        return listOfNotNull(
            if (along < -part) W else if (along > part) S else null,
            if (across < -part) A else if (across > part) D else null,
        )
    }

    /** Presses and releases whatever has changed, and moves the joystick. */
    private fun press() {
        val now = HashSet<Int>()
        var tiltX = 0f
        var tiltY = 0f
        for (finger in fingers.values) {
            when (finger) {
                is Finger.Walk -> {
                    now.addAll(walking(finger))
                    tiltX = finger.x - centreX()
                    tiltY = finger.y - centreY()
                }
                is Finger.Button -> now.add(finger.code)
                Finger.Look -> {}
            }
        }
        // the knob follows the finger, no further than the rim
        val rim = (stick.width - knob.width) / 2f
        val far = kotlin.math.hypot(tiltX, tiltY)
        val keep = if (far > rim && far > 0) rim / far else 1f
        knob.translationX = tiltX * keep
        knob.translationY = tiltY * keep
        for (code in held - now) key(code, false)
        for (code in now - held) key(code, true)
        held = now
    }

    /** Leaving the world lets go of every button, but not of a finger on a menu. */
    private fun letGo() {
        fingers.values.removeAll { it !is Finger.Look }
        press()
    }

    private fun circle(colour: Int) = GradientDrawable().apply {
        shape = GradientDrawable.OVAL
        setColor(colour)
        setStroke((resources.displayMetrics.density * 1.5f).toInt(), 0x88ffffff.toInt())
    }

    /** The controls for a world: a joystick on the left, A, B and Y on the right. */
    private fun controls(): View {
        val unit = unit()
        val layer = FrameLayout(this)

        val size = unit * 5 / 2
        knob = View(this).apply { background = circle(0x99ffffff.toInt()) }
        stick = FrameLayout(this).apply {
            background = circle(0x55000000)
            addView(knob, FrameLayout.LayoutParams(unit, unit, Gravity.CENTER))
        }
        layer.addView(stick, FrameLayout.LayoutParams(size, size, Gravity.BOTTOM or Gravity.START).apply {
            leftMargin = unit / 2
            bottomMargin = unit / 2
        })

        val round = unit * 4 / 5
        // placed as on a game pad: margins from the bottom right corner
        fun button(words: String, right: Int, bottom: Int, code: Int) {
            val view = label(words, 18f)
            view.background = circle(0x77000000)
            buttons.add(Press(view, code))
            layer.addView(view, FrameLayout.LayoutParams(round, round, Gravity.BOTTOM or Gravity.END).apply {
                rightMargin = right
                bottomMargin = bottom
            })
        }

        // GLFW's numbers for space, left shift and E
        button("A", unit * 3 / 2, unit / 2, 32)
        button("B", unit / 2, unit * 3 / 2, 340)
        button("Y", unit * 3 / 2, unit * 5 / 2, 69)
        layer.visibility = View.GONE
        controls = layer
        return layer
    }

    /** A game pad, gathered from Android's events into the shape GLFW reports. */
    private inner class Controller {
        private var keys = 0
        private var hat = 0
        private val sticks = FloatArray(4)
        private val triggers = floatArrayOf(-1f, -1f)
        private val squeezed = BooleanArray(2)
        private var connected = false

        fun key(event: KeyEvent): Boolean {
            if (!event.isFromSource(InputDevice.SOURCE_GAMEPAD) && !event.isFromSource(InputDevice.SOURCE_JOYSTICK)) {
                return false
            }
            val down = event.action == KeyEvent.ACTION_DOWN
            // some pads report their triggers only as buttons
            if (event.keyCode == KeyEvent.KEYCODE_BUTTON_L2 || event.keyCode == KeyEvent.KEYCODE_BUTTON_R2) {
                squeezed[if (event.keyCode == KeyEvent.KEYCODE_BUTTON_L2) 0 else 1] = down
            } else {
                val bit = BUTTONS[event.keyCode] ?: return false
                keys = if (down) keys or (1 shl bit) else keys and (1 shl bit).inv()
            }
            send()
            return true
        }

        fun motion(event: MotionEvent): Boolean {
            if (!event.isFromSource(InputDevice.SOURCE_JOYSTICK) || event.action != MotionEvent.ACTION_MOVE) return false
            sticks[0] = event.getAxisValue(MotionEvent.AXIS_X)
            sticks[1] = event.getAxisValue(MotionEvent.AXIS_Y)
            sticks[2] = event.getAxisValue(MotionEvent.AXIS_Z)
            sticks[3] = event.getAxisValue(MotionEvent.AXIS_RZ)
            // from 0..1 to GLFW's -1..1; the names differ between pads
            triggers[0] = maxOf(event.getAxisValue(MotionEvent.AXIS_LTRIGGER), event.getAxisValue(MotionEvent.AXIS_BRAKE)) * 2 - 1
            triggers[1] = maxOf(event.getAxisValue(MotionEvent.AXIS_RTRIGGER), event.getAxisValue(MotionEvent.AXIS_GAS)) * 2 - 1
            // the d-pad: up, right, down, left from bit 11
            val across = event.getAxisValue(MotionEvent.AXIS_HAT_X)
            val along = event.getAxisValue(MotionEvent.AXIS_HAT_Y)
            hat = (if (along < -0.5f) 1 shl 11 else 0) or (if (across > 0.5f) 1 shl 12 else 0) or
                (if (along > 0.5f) 1 shl 13 else 0) or (if (across < -0.5f) 1 shl 14 else 0)
            send()
            return true
        }

        private fun send() {
            if (!started) return
            connected = true
            pad(
                keys or hat, sticks[0], sticks[1], sticks[2], sticks[3],
                if (squeezed[0]) 1f else triggers[0], if (squeezed[1]) 1f else triggers[1],
            )
        }

        /** Forgets a pad that has been switched off, with whatever it was holding. */
        fun check() {
            if (!connected || InputDevice.getDeviceIds().any {
                    InputDevice.getDevice(it)?.supportsSource(InputDevice.SOURCE_GAMEPAD) == true
                }) {
                return
            }
            connected = false
            keys = 0
            hat = 0
            sticks.fill(0f)
            triggers.fill(-1f)
            squeezed.fill(false)
            pad(-1, 0f, 0f, 0f, 0f, -1f, -1f)
        }
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean = controller.key(event) || super.dispatchKeyEvent(event)

    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean =
        controller.motion(event) || super.dispatchGenericMotionEvent(event)

    // the buttons belong to a world; menus are tapped directly
    private val watch = object : Runnable {
        override fun run() {
            val now = state()
            guiScale = now shr 8 and 0xff
            controller.check()
            if (now and 1 != 0) note.visibility = View.GONE
            val drawn = now and 1 != 0
            val world = now and 2 != 0
            // the Rusting menu has its own back arrow, and these only cover it
            val rusting = now and 4 != 0
            if (controls.visibility == View.VISIBLE && !world) letGo()
            controls.visibility = if (world) View.VISIBLE else View.GONE
            escape.visibility = if (drawn && !rusting) View.VISIBLE else View.GONE
            chat.visibility = if (world) View.VISIBLE else View.GONE
            menu.visibility = if (world) View.VISIBLE else View.GONE
            keyboard.visibility = if (drawn && !world && !rusting) View.VISIBLE else View.GONE
            // one of its text boxes was tapped
            if (now and 8 != 0) openKeyboard()
            if (ownMenu && !rusting) closeKeyboard()
            ownMenu = rusting
            ticks.postDelayed(this, 250)
        }
    }

    // Back is Escape, which opens the game's menu and closes its screens
    @Deprecated("the simplest way to catch Back on every Android version we support")
    override fun onBackPressed() {
        if (!started) return
        tap(256)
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
        Os.setenv("HOME", filesDir.path, true)
        watchRecording()
        show(holder.surface, stretch)
        smooth(holder.surface)
        Thread(null, ::run, "java", 8L shl 20).start()
        watch.run()
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        if (started) show(holder.surface, stretch)
    }

    /**
     * Leaves a mark for the Rust side while the screen is being recorded or
     * cast, which Android can say from version 15.
     */
    private fun watchRecording() {
        val mark = File(cacheDir, "recording")
        mark.delete()
        if (Build.VERSION.SDK_INT < 35) return
        fun note(state: Int) {
            if (state == WindowManager.SCREEN_RECORDING_STATE_VISIBLE) mark.createNewFile() else mark.delete()
        }
        note(windowManager.addScreenRecordingCallback(mainExecutor) { note(it) })
    }

    /** Asks for the screen's fastest rate; phones otherwise hold many apps at 60. */
    private fun smooth(surface: Surface) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            @Suppress("DEPRECATION")
            val screen = windowManager.defaultDisplay
            val fastest = screen.supportedModes.maxOf { it.refreshRate }
            surface.setFrameRate(fastest, Surface.FRAME_RATE_COMPATIBILITY_DEFAULT)
        }
    }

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
        // Android's names for a pad's buttons, against GLFW's numbers
        private val BUTTONS = mapOf(
            KeyEvent.KEYCODE_BUTTON_A to 0, KeyEvent.KEYCODE_BUTTON_B to 1,
            KeyEvent.KEYCODE_BUTTON_X to 2, KeyEvent.KEYCODE_BUTTON_Y to 3,
            KeyEvent.KEYCODE_BUTTON_L1 to 4, KeyEvent.KEYCODE_BUTTON_R1 to 5,
            KeyEvent.KEYCODE_BUTTON_SELECT to 6, KeyEvent.KEYCODE_BUTTON_START to 7,
            KeyEvent.KEYCODE_BUTTON_MODE to 8, KeyEvent.KEYCODE_BUTTON_THUMBL to 9,
            KeyEvent.KEYCODE_BUTTON_THUMBR to 10, KeyEvent.KEYCODE_DPAD_UP to 11,
            KeyEvent.KEYCODE_DPAD_RIGHT to 12, KeyEvent.KEYCODE_DPAD_DOWN to 13,
            KeyEvent.KEYCODE_DPAD_LEFT to 14,
        )
        // GLFW's numbers for the walking keys
        private const val W = 87
        private const val A = 65
        private const val S = 83
        private const val D = 68
        const val HOME = "home"
        const val LOG = "game.log"
    }
}
