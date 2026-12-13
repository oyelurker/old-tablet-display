package org.oldtabletdisplay.viewer

import android.app.Activity
import android.os.Bundle
import android.view.Gravity
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.Button
import java.util.concurrent.Executors

class MainActivity : Activity(), SurfaceHolder.Callback {
    private val worker = Executors.newSingleThreadExecutor()
    private lateinit var view: SurfaceView
    private lateinit var waiting: View
    private var client: StreamClient? = null

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        view = SurfaceView(this)
        view.holder.addCallback(this)
        // The centered SurfaceView is the rendered rectangle. Bars belong to its parent.
        view.setOnTouchListener { surface, event ->
            waiting.visibility == View.GONE && client?.touch?.onTouch(surface, event) == true
        }
        waiting = layoutInflater.inflate(R.layout.waiting, null)
        val help = waiting.findViewById<View>(R.id.instructions)
        waiting.findViewById<Button>(R.id.help).apply {
            setOnClickListener {
                val expand = help.visibility != View.VISIBLE
                help.visibility = if (expand) View.VISIBLE else View.GONE
                setText(if (expand) R.string.hide_help else R.string.show_help)
            }
        }
        setContentView(FrameLayout(this).apply {
            addView(view)
            addView(waiting)
        })
    }

    @Suppress("DEPRECATION")
    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) window.decorView.systemUiVisibility =
            View.SYSTEM_UI_FLAG_FULLSCREEN or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
                View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        waiting.visibility = View.VISIBLE
        val next = StreamClient(holder.surface, { source, streaming ->
            view.post {
                if (client === source) waiting.visibility = if (streaming) View.GONE else View.VISIBLE
            }
        }) { width, height ->
            view.post {
                val parent = view.parent as? View ?: return@post
                val scale = minOf(parent.width.toFloat() / width, parent.height.toFloat() / height)
                view.layoutParams = FrameLayout.LayoutParams(
                    (scale * width).toInt(), (scale * height).toInt(), Gravity.CENTER
                )
            }
        }
        client = next
        worker.execute(next)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = Unit

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        client?.stop()
        client = null
    }

    override fun onDestroy() {
        client?.stop()
        worker.shutdown()
        super.onDestroy()
    }
}
