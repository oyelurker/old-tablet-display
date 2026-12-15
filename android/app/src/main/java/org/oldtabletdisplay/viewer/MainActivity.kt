package org.oldtabletdisplay.viewer

import android.animation.ValueAnimator
import android.app.Activity
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.view.Gravity
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.FrameLayout
import android.widget.TextView
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit

class MainActivity : Activity(), SurfaceHolder.Callback {
    // One surface owner at a time, including during activity recreation.
    // Retire the idle receiver when the viewer is backgrounded.
    private companion object {
        val worker = ThreadPoolExecutor(
            0, 1, 3, TimeUnit.SECONDS, LinkedBlockingQueue<Runnable>()
        ) { Thread(it, "Video receiver") }
    }
    private lateinit var view: SurfaceView
    private lateinit var waiting: View
    private lateinit var title: TextView
    private var client: StreamClient? = null
    private var foreground = false
    private var surfaceReady = false
    private var videoWidth = 0
    private var videoHeight = 0
    private var generation = 0

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        view = SurfaceView(this)
        view.holder.addCallback(this)
        view.setOnTouchListener { surface, event ->
            waiting.visibility == View.GONE && client?.touch?.onTouch(surface, event) == true
        }
        waiting = layoutInflater.inflate(R.layout.waiting, null)
        waiting.prepareGlass()
        title = waiting.findViewById(R.id.status)
        val help = waiting.findViewById<View>(R.id.instructions)
        waiting.findViewById<Button>(R.id.help).apply {
            setOnClickListener {
                val expand = help.visibility != View.VISIBLE
                help.visibility = if (expand) View.VISIBLE else View.GONE
                setCompoundDrawablesRelativeWithIntrinsicBounds(
                    R.drawable.question, 0, if (expand) R.drawable.up else R.drawable.down, 0
                )
                if (expand) help.post { if (help.isShown) waiting.scrollTo(0, help.bottom) }
                setText(if (expand) R.string.hide_help else R.string.show_help)
            }
        }
        setContentView(FrameLayout(this).apply {
            setBackgroundColor(Color.BLACK)
            addView(view)
            addView(waiting)
            addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> fitVideo() }
        })
    }

    private fun fitVideo() {
        val parent = view.parent as? View ?: return
        if (videoWidth <= 0 || videoHeight <= 0 || parent.width == 0 || parent.height == 0) return
        val scale = minOf(parent.width.toDouble() / videoWidth, parent.height.toDouble() / videoHeight)
        val w = (scale * videoWidth).toInt().coerceAtLeast(1)
        val h = (scale * videoHeight).toInt().coerceAtLeast(1)
        if (view.layoutParams.width != w || view.layoutParams.height != h) {
            view.layoutParams = FrameLayout.LayoutParams(w, h, Gravity.CENTER)
            Log.i("TabletDisplay", "Video bounds ${w}x${h} in ${parent.width}x${parent.height}")
        }
    }

    private fun showWaiting(message: Int) {
        generation++
        waiting.animate().cancel()
        waiting.alpha = 1f
        waiting.visibility = View.VISIBLE
        title.setText(message)
        waiting.findViewById<View>(R.id.pairing).visibility = View.GONE
        waiting.findViewById<View>(R.id.standby).visibility = View.VISIBLE
        waiting.findViewById<TextView>(R.id.code).apply {
            text = ""
            contentDescription = null
        }
        waiting.findViewById<Button>(R.id.allow).setOnClickListener(null)
        waiting.findViewById<Button>(R.id.deny).setOnClickListener(null)
    }

    private fun revealVideo() {
        val token = ++generation
        val finish = Runnable {
            if (token == generation) {
                waiting.visibility = View.GONE
                Log.i("TabletDisplay", "Video visible")
            }
        }
        if (Build.VERSION.SDK_INT >= 26 && !ValueAnimator.areAnimatorsEnabled()) {
            finish.run()
        } else {
            waiting.animate().alpha(0f).setDuration(150).withEndAction(finish).start()
        }
    }

    @Suppress("DEPRECATION")
    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) window.decorView.systemUiVisibility =
            View.SYSTEM_UI_FLAG_FULLSCREEN or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
                View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
    }

    private fun reconcile() {
        if (!foreground || !surfaceReady) {
            val old = client ?: return
            client = null
            showWaiting(R.string.waiting_title)
            old.stop()
            return
        }
        if (client != null) return
        val next = StreamClient(view.holder.surface, { source, request ->
            runOnUiThread {
                if (source !== client) return@runOnUiThread
                showWaiting(R.string.compare)
                waiting.scrollTo(0, 0)
                waiting.findViewById<View>(R.id.standby).visibility = View.GONE
                waiting.findViewById<View>(R.id.pairing).visibility = View.VISIBLE
                waiting.findViewById<TextView>(R.id.code).apply {
                    text = request.code.chunked(4).joinToString(" ")
                    contentDescription = request.code.toList().joinToString(" ")
                }
                waiting.findViewById<Button>(R.id.allow).setOnClickListener {
                    request.answer(true)
                    showWaiting(R.string.wait_for_pc)
                }
                waiting.findViewById<Button>(R.id.deny).setOnClickListener {
                    request.answer(false)
                    showWaiting(R.string.rejected)
                }
            }
        }) { source, state, width, height ->
            runOnUiThread {
                if (source !== client) return@runOnUiThread
                when (state) {
                    VideoState.STARTING -> {
                        videoWidth = width
                        videoHeight = height
                        fitVideo()
                        showWaiting(R.string.starting_title)
                    }
                    VideoState.PLAYING -> revealVideo()
                    VideoState.REJECTED -> showWaiting(R.string.rejected)
                    VideoState.RETRYING -> showWaiting(R.string.retrying_title)
                }
            }
        }
        client = next
        worker.execute(next)
    }

    override fun onStart() {
        super.onStart()
        foreground = true
        reconcile()
    }

    override fun onStop() {
        foreground = false
        reconcile()
        super.onStop()
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        surfaceReady = true
        reconcile()
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = fitVideo()

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        surfaceReady = false
        reconcile()
    }

    override fun onDestroy() {
        foreground = false
        reconcile()
        super.onDestroy()
    }
}
