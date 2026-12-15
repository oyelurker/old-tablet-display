package org.oldtabletdisplay.viewer

import android.app.Activity
import android.app.Instrumentation
import android.content.Intent
import android.content.pm.ActivityInfo
import android.os.Bundle
import android.os.SystemClock
import android.view.MotionEvent
import android.view.SurfaceView
import android.view.View
import android.view.ViewGroup
import kotlin.math.abs

/** Run with a live 16:10 host. No test dependencies or hooks in the release APK. */
class ViewerChecks : Instrumentation() {
    private var current: Activity? = null // main thread only

    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        start()
    }

    override fun callActivityOnResume(activity: Activity) {
        super.callActivityOnResume(activity)
        current = activity
    }

    override fun callActivityOnPause(activity: Activity) {
        if (current === activity) current = null
        super.callActivityOnPause(activity)
    }

    override fun onStart() {
        val report = StringBuilder()
        val code = try {
            startActivitySync(Intent(targetContext, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            awaitVideo(false, report, 80_000) // Includes up to 60 seconds for manual pairing.
            rotate(ActivityInfo.SCREEN_ORIENTATION_PORTRAIT)
            awaitVideo(true, report)
            rotate(ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE)
            awaitVideo(false, report)
            report.append("PASS")
            Activity.RESULT_OK
        } catch (failure: Throwable) {
            report.append("FAIL ").append(failure.stackTraceToString())
            Activity.RESULT_CANCELED
        }
        finish(code, Bundle().apply { putString(REPORT_KEY_STREAMRESULT, report.toString()) })
    }

    private fun rotate(orientation: Int) {
        runOnMainSync { current?.requestedOrientation = orientation }
    }

    private fun awaitVideo(portrait: Boolean, report: StringBuilder, timeout: Long = 20_000) {
        val deadline = SystemClock.elapsedRealtime() + timeout
        while (SystemClock.elapsedRealtime() < deadline) {
            var ready = false
            var failure: Throwable? = null
            runOnMainSync {
                val content = current?.findViewById<ViewGroup>(android.R.id.content) ?: return@runOnMainSync
                val root = content.getChildAt(0) as? ViewGroup ?: return@runOnMainSync
                val video = root.getChildAt(0) as? SurfaceView ?: return@runOnMainSync
                if (root.getChildAt(1).visibility != View.GONE || !video.holder.surface.isValid ||
                    root.width == 0 || (root.height > root.width) != portrait) return@runOnMainSync
                // Report assertions to the runner instead of crashing the UI thread.
                failure = runCatching {
                    report.appendLine("Window ${root.width}x${root.height}, video ${video.width}x${video.height} at ${video.left},${video.top}")
                    check(abs(video.width * 10 - video.height * 16) <= 16)
                    check(abs(video.left + video.right - root.width) <= 1)
                    check(abs(video.top + video.bottom - root.height) <= 1)
                    check(video.width >= root.width - 1 || video.height >= root.height - 1)
                    if (portrait) {
                        check(video.top > 0)
                        checkMargins(root, video)
                    }
                }.exceptionOrNull()
                ready = true
            }
            failure?.let { throw it }
            if (ready) return
            SystemClock.sleep(150)
        }
        error("No rendered video for portrait=$portrait")
    }

    private fun checkMargins(root: ViewGroup, video: SurfaceView) {
        // Intercept inside this test activity. No simulated clicks reach the PC.
        var hits = 0
        video.setOnTouchListener { _, event ->
            if (event.actionMasked == MotionEvent.ACTION_DOWN) hits++
            true
        }
        for (y in listOf(video.top - 1, video.bottom, video.top, video.bottom - 1)) {
            val down = SystemClock.uptimeMillis()
            for (action in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
                val event = MotionEvent.obtain(down, down, action, root.width / 2f, y.toFloat(), 0)
                root.dispatchTouchEvent(event)
                event.recycle()
            }
            if (y < video.top || y >= video.bottom) check(hits == 0)
        }
        check(hits == 2)
    }
}
