package org.oldtabletdisplay.viewer

import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.os.Build
import android.util.Log
import android.view.Surface
import java.nio.ByteBuffer
import kotlin.concurrent.thread

class AvcDecoder(
    surface: Surface,
    data: ByteArray,
    size: Int,
    resize: (Int, Int) -> Unit,
    firstFrame: () -> Unit,
    abort: () -> Unit
) {
    private val codec: MediaCodec
    private val renderer: Thread
    @Volatile private var running = true

    init {
        val header = ByteBuffer.wrap(data, 0, size)
        val width = header.short.toInt() and 0xffff
        val height = header.short.toInt() and 0xffff
        require(width > 0 && height > 0 && header.int == 1 && header.get().toInt() and 31 == 7)
        val pps = (9 until size - 4).first {
            header.getInt(it) == 1 && header.get(it + 4).toInt() and 31 == 8
        }
        val mime = MediaFormat.MIMETYPE_VIDEO_AVC
        val format = MediaFormat.createVideoFormat(mime, width, height)
        format.setByteBuffer("csd-0", ByteBuffer.wrap(data.copyOfRange(4, pps)))
        format.setByteBuffer("csd-1", ByteBuffer.wrap(data.copyOfRange(pps, size)))
        format.setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, width * height * 3 / 2)
        resize(width, height)
        codec = MediaCodec.createDecoderByType(mime)
        try {
            if (Build.VERSION.SDK_INT >= 30 &&
                codec.codecInfo.getCapabilitiesForType(mime)
                    .isFeatureSupported(MediaCodecInfo.CodecCapabilities.FEATURE_LowLatency)) {
                format.setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
            }
            codec.configure(format, surface, null, 0)
            codec.start()
        } catch (failure: Exception) {
            codec.release()
            throw failure
        }

        // Drain independently so a static desktop's last frame still gets displayed.
        renderer = thread(name = "AVC output") {
            val info = MediaCodec.BufferInfo()
            var first = true
            try {
                while (running) {
                    val index = codec.dequeueOutputBuffer(info, 20_000)
                    if (index >= 0) {
                        codec.releaseOutputBuffer(index, true)
                        if (first) {
                            first = false
                            firstFrame()
                        }
                    }
                }
            } catch (failure: Exception) {
                if (running) {
                    Log.w("TabletDisplay", "Decode failed", failure)
                    abort()
                }
            }
        }
    }

    fun submit(bytes: ByteArray, size: Int) {
        val index = codec.dequeueInputBuffer(500_000)
        check(index >= 0) { "Decoder input stalled" }
        val buffer = checkNotNull(codec.getInputBuffer(index))
        buffer.clear()
        buffer.put(bytes, 0, size)
        codec.queueInputBuffer(index, 0, size, System.nanoTime() / 1000, 0)
    }

    fun close() {
        running = false
        renderer.join()
        codec.release()
    }
}
