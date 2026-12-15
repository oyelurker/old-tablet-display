package org.oldtabletdisplay.viewer

import android.util.Log
import android.view.Surface
import java.io.DataInputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

class RetryDelay {
    private var millis = 500L
    private val cancelled = CountDownLatch(1)

    fun cancel() { cancelled.countDown() }
    fun reset() { millis = 500L }

    fun pause() {
        cancelled.await(millis, TimeUnit.MILLISECONDS)
        millis = minOf(2000L, millis * 2)
    }
}

enum class VideoState { STARTING, PLAYING, RETRYING, REJECTED }

class StreamClient(
    private val surface: Surface,
    private val prompt: (StreamClient, PairPrompt) -> Unit,
    private val status: (StreamClient, VideoState, Int, Int) -> Unit
) : Runnable {
    private val retry = RetryDelay()
    @Volatile private var stopped = false
    @Volatile private var connection: Socket? = null

    @Volatile var touch: TouchClient? = null
        private set

    fun stop() {
        stopped = true
        retry.cancel()
        touch?.stop()
        connection?.close()
    }

    override fun run() {
        Log.i("TabletDisplay", "Waiting for USB host")
        while (!stopped && surface.isValid) {
            try {
                Socket().use { socket ->
                    connection = socket
                    if (stopped) return
                    socket.tcpNoDelay = true
                    socket.connect(InetSocketAddress("127.0.0.1", 7000), 1500)
                    var prompted = false
                    val (video, grant) = try {
                        Pairing.video(socket, { stopped }) {
                            prompted = true
                            prompt(this, it)
                        }
                    } catch (error: java.io.IOException) {
                        if (prompted) throw SessionRejected()
                        throw error
                    }
                    video.use { receive(it, grant) }
                }
            } catch (_: SessionRejected) {
                if (!stopped) status(this, VideoState.REJECTED, 0, 0)
            } catch (_: java.io.IOException) {
                // ADB can accept loopback connections and close them without a host.
            } catch (error: Exception) {
                if (!stopped) Log.w("TabletDisplay", "Stream rejected", error)
            } finally {
                connection = null
            }
            if (!stopped) retry.pause()
        }
    }

    private fun receive(socket: Socket, grant: TouchGrant) {
        val input = DataInputStream(socket.getInputStream())
        var decoder: AvcDecoder? = null
        var firstPacket = true
        var configuration: ByteArray? = null
        var bytes = ByteArray(64 * 1024)
        try {
            // Only limit startup. An unchanged desktop can legitimately send no frames.
            socket.soTimeout = 10000
            while (!stopped) {
                val header = input.readInt()
                val size = header and 0xffffff
                require(size > 0)
                if (size > bytes.size) bytes = ByteArray(size)
                input.readFully(bytes, 0, size)
                when (header ushr 24) {
                    1 -> {
                        val next = bytes.copyOf(size)
                        if (next.contentEquals(configuration)) continue
                        decoder?.close()
                        decoder = null
                        configuration = next
                        decoder = AvcDecoder(surface, next, size, { w, h ->
                            status(this, VideoState.STARTING, w, h)
                        }, {
                            if (!stopped) {
                                retry.reset()
                                status(this, VideoState.PLAYING, 0, 0)
                                Log.i("TabletDisplay", "Video connected")
                            }
                        }) { socket.close() }
                        if (touch == null && !stopped) touch = TouchClient(grant)
                    }
                    2 -> {
                        checkNotNull(decoder).submit(bytes, size)
                        if (firstPacket) {
                            socket.soTimeout = 0
                            firstPacket = false
                        }
                    }
                    else -> error("Unknown packet type")
                }
            }
        } finally {
            touch?.stop()
            touch = null
            try {
                decoder?.close()
            } finally {
                if (configuration != null && !stopped) {
                    status(this, VideoState.RETRYING, 0, 0)
                    Log.i("TabletDisplay", "Video disconnected")
                }
            }
        }
    }
}
