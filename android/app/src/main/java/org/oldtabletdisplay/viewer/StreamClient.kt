package org.oldtabletdisplay.viewer

import android.util.Log
import android.view.Surface
import java.io.DataInputStream
import java.net.InetSocketAddress
import java.net.Socket

class StreamClient(
    private val surface: Surface,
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
        while (!stopped && surface.isValid) {
            try {
                Socket().use { socket ->
                    connection = socket
                    if (stopped) return
                    socket.tcpNoDelay = true
                    socket.connect(InetSocketAddress("127.0.0.1", 7000), 1500)
                    receive(socket)
                }
            } catch (error: Exception) {
                if (!stopped) Log.w("TabletDisplay", "Stream interrupted: $error")
            } finally {
                connection = null
            }
            if (!stopped) Thread.sleep(500)
        }
    }

    private fun receive(socket: Socket) {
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
                        decoder = AvcDecoder(surface, bytes, size, resize) { socket.close() }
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
