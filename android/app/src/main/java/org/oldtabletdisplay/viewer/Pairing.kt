package org.oldtabletdisplay.viewer

import java.io.DataInputStream
import java.io.IOException
import java.net.Socket
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.util.concurrent.CountDownLatch
import java.net.SocketTimeoutException
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import javax.net.ssl.X509TrustManager

class PairPrompt(val code: String) {
    private val ready = CountDownLatch(1)
    @Volatile private var approved = false

    @Synchronized fun answer(allow: Boolean) {
        if (ready.count == 0L) return
        approved = allow
        ready.countDown()
    }

    fun await(socket: SSLSocket, stopped: () -> Boolean): Boolean {
        val end = android.os.SystemClock.elapsedRealtime() + 60_000
        socket.soTimeout = 150
        while (!stopped() && android.os.SystemClock.elapsedRealtime() < end) {
            if (ready.count == 0L) return approved
            try {
                // No server data is valid before local consent. EOF cancels the prompt.
                socket.inputStream.read()
                return false
            } catch (_: SocketTimeoutException) {
                // Poll consent and cancellation.
            }
        }
        return false
    }
}

class SessionRejected : IOException()
class TouchGrant(val fingerprint: ByteArray, val key: ByteArray)

// Kept only for this process. No disk, Intent extras, clipboard or backups.
object Pairing {
    private val hello = byteArrayOf(0x7f, 0, 0, 2)
    private val random = SecureRandom()
    private var ticket: TouchGrant? = null
    private fun sha(data: ByteArray) = MessageDigest.getInstance("SHA-256").digest(data)
    private fun DataInputStream.block() = ByteArray(32).also { readFully(it) }

    // A new host is authenticated by comparing the commitment-bound codes.
    // A reconnect or touch grant is sent only after verifying the pinned leaf.
    private class Identity(private val pin: ByteArray?) : X509TrustManager {
        override fun getAcceptedIssuers() = emptyArray<X509Certificate>()
        override fun checkClientTrusted(chain: Array<X509Certificate>, authType: String) {
            throw CertificateException()
        }
        override fun checkServerTrusted(chain: Array<X509Certificate>, authType: String) {
            val leaf = chain.singleOrNull() ?: throw CertificateException()
            leaf.checkValidity()
            leaf.verify(leaf.publicKey)
            if (pin != null && !MessageDigest.isEqual(pin, sha(leaf.encoded))) throw CertificateException()
        }
    }

    private fun open(raw: Socket, role: Char, pin: ByteArray?): SSLSocket {
        raw.soTimeout = 4000
        val header = ByteArray(4)
        try {
            DataInputStream(raw.getInputStream()).readFully(header)
        } catch (_: java.net.SocketTimeoutException) {
            throw SessionRejected()
        }
        if (!header.contentEquals(hello)) throw SessionRejected()
        val context = SSLContext.getInstance("TLS")
        context.init(null, arrayOf(Identity(pin)), random)
        val tls = context.socketFactory.createSocket(raw, "localhost", raw.port, true) as SSLSocket
        tls.enabledProtocols = tls.supportedProtocols.filter { it == "TLSv1.2" || it == "TLSv1.3" }.toTypedArray()
        tls.startHandshake()
        tls.outputStream.write(hello + role.code.toByte())
        return tls
    }

    fun video(raw: Socket, stopped: () -> Boolean, show: (PairPrompt) -> Unit): Pair<SSLSocket, TouchGrant> {
        val tls = open(raw, 'V', null)
        val fingerprint = sha(tls.session.peerCertificates.first().encoded)
        val input = DataInputStream(tls.inputStream)
        val output = tls.outputStream
        when (input.readUnsignedByte()) {
            'P'.code -> {
                val commitment = input.block()
                val tablet = ByteArray(32).also { random.nextBytes(it) }
                output.write(tablet)
                val host = input.block()
                if (!MessageDigest.isEqual(commitment, sha(host))) throw SessionRejected()
                val digest = sha(fingerprint + host + tablet)
                val digits = (java.nio.ByteBuffer.wrap(digest).int.toLong() and 0xffffffffL) % 100000000L
                val request = PairPrompt(digits.toString().padStart(8, '0'))
                show(request)
                if (!request.await(tls, stopped)) throw SessionRejected()
                output.write(1)
                tls.soTimeout = 65000
            }
            'R'.code -> {
                val saved = ticket ?: throw SessionRejected()
                if (!MessageDigest.isEqual(fingerprint, saved.fingerprint)) throw SessionRejected()
                output.write(saved.key)
            }
            else -> throw SessionRejected()
        }
        if (input.read() != 'Y'.code) throw SessionRejected()
        val resume = input.block()
        val grant = TouchGrant(fingerprint, input.block())
        ticket?.key?.fill(0)
        ticket = TouchGrant(fingerprint, resume)
        output.write(1)
        return tls to grant
    }

    fun touch(raw: Socket, grant: TouchGrant): SSLSocket {
        val tls = open(raw, 'T', grant.fingerprint)
        tls.outputStream.write(grant.key)
        if (tls.inputStream.read() != 'Y'.code) throw SessionRejected()
        tls.soTimeout = 0
        return tls
    }
}
