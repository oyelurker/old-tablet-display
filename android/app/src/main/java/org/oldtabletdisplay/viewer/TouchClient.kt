package org.oldtabletdisplay.viewer

import android.view.MotionEvent
import android.view.View
import java.io.IOException
import java.net.InetSocketAddress
import java.net.Socket
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.thread
import kotlin.concurrent.withLock
import kotlin.math.roundToInt

class TouchClient(private val grant: TouchGrant) {
    private val lock = ReentrantLock()
    private val retry = RetryDelay()
    private val ready = lock.newCondition()
    private val queue = LongArray(32)
    private var head = 0
    private var count = 0
    private var pointer = -1
    private var connected = false
    @Volatile private var stopped = false
    @Volatile private var socket: Socket? = null

    init {
        thread(name = "Touch sender") { run() }
    }

    private fun normalize(value: Float, size: Int): Int =
        (value * 65535f / maxOf(1, size - 1)).roundToInt().coerceIn(0, 65535)

    fun onTouch(view: View, event: MotionEvent): Boolean = lock.withLock {
        if (!connected) return false
        if (event.actionMasked == MotionEvent.ACTION_DOWN &&
            (event.x < 0 || event.y < 0 || event.x >= view.width || event.y >= view.height)) return false
        val action = when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                pointer = event.getPointerId(0)
                0
            }
            MotionEvent.ACTION_MOVE -> 1
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                if (event.getPointerId(event.actionIndex) != pointer) return true
                2
            }
            MotionEvent.ACTION_CANCEL -> 3
            else -> return true
        }
        if (pointer < 0) return true
        val index = event.findPointerIndex(pointer)
        if (index < 0 || action == 3) {
            enqueue(3, 0, 0)
            pointer = -1
        } else {
            val x = normalize(event.getX(index), view.width)
            val y = normalize(event.getY(index), view.height)
            enqueue(action, x, y)
            if (action == 2) pointer = -1
        }
        true
    }

    // Pack primitives only. Replace an unsent move, preserving taps and releases.
    private fun enqueue(action: Int, x: Int, y: Int) {
        val last = (head + count + queue.size - 1) % queue.size
        if (action == 1 && count > 0 && queue[last] ushr 40 == 1L) count--
        if (count == queue.size) {
            // A stalled writer must never strand a pressed button.
            count = 0
            pointer = -1
            queue[head] = 3L shl 40
        } else {
            queue[(head + count) % queue.size] =
                (action.toLong() shl 40) or (x.toLong() shl 16) or y.toLong()
        }
        count++
        ready.signal()
    }

    fun stop() {
        stopped = true
        retry.cancel()
        disconnect()
        socket?.close()
    }

    private fun disconnect() = lock.withLock {
        connected = false
        count = 0
        pointer = -1
        ready.signal()
    }

    private fun run() {
        val packet = ByteArray(6)
        val address = InetSocketAddress("127.0.0.1", 7001)
        while (!stopped) {
            try {
                Socket().use { current ->
                    socket = current
                    if (stopped) return
                    current.tcpNoDelay = true
                    current.connect(address, 1500)
                    val secure = Pairing.touch(current, grant)
                    retry.reset()
                    val output = secure.outputStream
                    lock.withLock { connected = !stopped }
                    // Detect EOF even while idle, before the next tap.
                    thread(name = "Touch EOF") {
                        try {
                            secure.inputStream.read()
                        } catch (_: IOException) {
                        } finally {
                            lock.withLock {
                                if (socket === current) disconnect()
                            }
                            current.close()
                        }
                    }
                    while (true) {
                        val value = lock.withLock {
                            while (connected && count == 0) ready.await()
                            if (!connected) return@use
                            val next = queue[head]
                            head = (head + 1) % queue.size
                            count--
                            next
                        }
                        for (i in 0 until 6) packet[i] = (value ushr (40 - 8 * i)).toByte()
                        output.write(packet)
                    }
                }
            } catch (_: Exception) {
                // ADB may disappear independently of video.
            } finally {
                socket = null
                disconnect()
            }
            if (!stopped) retry.pause()
        }
    }
}
