package org.oldtabletdisplay.viewer

import android.util.Log
import android.view.Surface
import java.io.DataInputStream
import java.net.InetSocketAddress
import java.net.Socket

class RetryDelay {
    private var millis = 500L

    fun reset() { millis = 500L }

    fun pause() {
        Thread.sleep(millis)
        millis = minOf(2000L, millis * 2)
    }
}

class StreamClient(
    private val surface: Surface,
    private val status: (StreamClient, Boolean) -> Unit,
    private val resize: (Int, Int) -> Unit
) : Runnable {
    @Volatile private var stopped = false
    @Volatile private var connection: Socket? = null

    @Volatile var touch: TouchClient? = null
        private set

    fun stop() {
        touch?.stop()
        stopped = true
        connection?.close()
    }

    override fun run() {
        val retry = RetryDelay()
        Log.i("TabletDisplay", "Waiting for USB host")
        while (!stopped && surface.isValid) {
            var streaming = false
            try {
                Socket().use { socket ->
                    connection = socket
                    if (stopped) return
                    socket.tcpNoDelay = true
                    socket.connect(InetSocketAddress("127.0.0.1", 7000), 1500)
                    // ADB can accept loopback and immediately close it with no host.
                    // Only count a session once the decoder produces output.
                    receive(socket) {
                        if (!streaming && !stopped) {
                            streaming = true
                            retry.reset()
                            status(this, true)
                            Log.i("TabletDisplay", "Video connected")
                        }
                    }
                }
            } catch (error: Exception) {
                if (streaming && !stopped) Log.i("TabletDisplay", "Video disconnected: $error")
            } finally {
                connection = null
                if (streaming && !stopped) status(this, false)
            }
            if (!stopped) retry.pause()
        }
    }

    private fun receive(socket: Socket, firstFrame: () -> Unit) {
        val input = DataInputStream(socket.getInputStream())
        var decoder: AvcDecoder? = null
        var bytes = ByteArray(64 * 1024)
        try {
            while (!stopped) {
                val header = input.readInt()
                val size = header and 0xffffff
                require(size > 0)
                if (size > bytes.size) bytes = ByteArray(size)
                input.readFully(bytes, 0, size)
                when (header ushr 24) {
                    1 -> {
                        decoder?.close()
                        decoder = null
                        decoder = AvcDecoder(surface, bytes, size, resize, firstFrame) { socket.close() }
                        if (touch == null && !stopped) touch = TouchClient()
                    }
                    2 -> checkNotNull(decoder).submit(bytes, size)
                    else -> error("Unknown packet type")
                }
            }
        } finally {
            touch?.stop()
            touch = null
            decoder?.close()
        }
    }
}
